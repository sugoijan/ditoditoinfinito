# Writing a song source plugin

A **song source plugin** lets the DitoDitoInfinito desktop app search a
source of songs and fetch them: songs on a site you run, a catalog of
your own, a folder layout the game does not know. The player can then
import a fetched song, play it without importing it, or add it to an
online room. Your plugin does not know which; it only fetches.

This crate, `ddi-source-sdk`, is the start of the kit for writing one in
Rust. It lives in the game's repository for now and will move to a
repository of its own once the interface settles. The protocol itself is
`ddi-source-protocol` (`crates/source-protocol/`); a plugin in another
language speaks it directly, and `crates/source-protocol/vectors/v1.json`
has frames as bytes for checking an implementation.

The game ships no plugin and endorses none. Plugins are an advanced
feature: a player installs yours by choice.

## What a plugin is

- **A native program**, started by the game when it needs it and spoken
  to over its standard input and output. It is stopped after a minute
  with nothing to do, and when the game exits.
- **It runs with the player's own access**, like plugins of other desktop
  software: it does its own network and file access, and the game does
  not confine it. If your plugin runs something untrusted (a downloaded
  script, a site's player), confine that yourself. It is started with
  the player's environment less the game's own variables (every one
  named `DDI_…`): `PATH`, `HOME`, the temporary folder, the locale and
  proxy settings are there as for any program. Each time the game
  starts it, it hashes your executable again and runs it only where it
  is the program the player switched on (the SHA-256 shown); one
  replaced since is not run until the player's Look again reads the
  folder. On macOS and Linux it runs a private copy of exactly the bytes
  it hashed, under your executable's own file name, from a folder of the
  game's own that exists while your plugin runs: your working folder is
  your plugin's folder, and your program's file name is its own, but its
  folder is not, so find your files from the working folder (or the
  folders the game gives you), not beside your executable.
- **It is one self-contained executable**: statically linked, or a
  bundle that is a single file. On macOS and Linux the game runs a
  private copy of that one file alone, so a shared library beside your
  executable is not loaded and a bundle that is a folder (an executable
  with its libraries or runtime next to it) does not start. Build the
  same single file for Windows too. Data files your plugin needs (a
  catalog, templates) may sit in its folder: open them from the working
  folder, as above.
- **Every capability is optional.** Implement what your source does:
  `open` (resolve what the player gives: a folder, a link, text),
  `search` (with filters you declare), `browse`, `describe` (an item's
  metadata) and `fetch`. Declare them in your manifest and in
  [`Info`](src/lib.rs); the game asks only for those.
- **What you fetch is read by the game itself.** Your metadata describes
  an item for the screens; the charts, digests and files the game plays
  are what its own parsers read from the files you deliver, held to the
  same limits as any downloaded pack.
- **The game holds you to the protocol's limits.** A message past one,
  out of order, or a plugin that goes silent for 30 seconds during an
  operation, takes more than 60 seconds over a search, or ignores a cancel
  for 5 seconds, is stopped; three such ends in a run and the plugin is
  off until the next. The SDK checks what it sends before it sends it.

## Installing one

A plugin is a folder in the game's data folder, `plugins/<id>/`:

```text
plugins/my-songs/
  plugin.toml
  bin/aarch64-macos/my-songs
  bin/x86_64-linux/my-songs
  bin/x86_64-windows/my-songs.exe
  LICENSE
```

`plugin.toml`:

```toml
id = "my-songs"                 # the folder's name
name = { en = "My Songs", ja = "マイソング" }
publisher = "You"
version = "1.0.0"
homepage = "https://example.org/songs"
protocol = [1]
executable = "my-songs"
capabilities = ["search", "filters", "metadata", "fetch"]
inputs = []                     # or ["folder"], ["url"], ["link"], ["text"]
reach = "keep"                  # or "rooms", or "play": how far your songs may go
attribution = { required = true, link_back = true }
```

A plugin found there is **off until the player switches it on**.

### How far your songs may go

`reach` says what a player may do with a song your plugin fetched, in
three steps, each allowing everything before it:

1. `play`: play it on this computer, without importing it. Nothing is
   added to the library, and the song is gone when the game exits.
2. `rooms`: play it, and add it to an online room (the game uploads it
   to the room for the other players, for as long as the room lists it),
   still without importing it.
3. `keep`: all of that, and import it into the player's library, where
   it stays as any song of theirs.

A manifest that says nothing allows everything (`keep`). An item may
lower its source's level for itself (`ItemMeta::reach`), never raise
it: an item that names a higher step than your manifest is held to the
manifest's. There is no "keep it but do not share it": a song that may
be kept may go to rooms, so choose `play` for that, or accept rooms.

This is a wish the game honors, not a protection. The game offers only
the buttons your level allows and checks it again when each is pressed,
but a player can always copy files by hand, and a song played is
decoded on their computer like any other. The
game shows your executable's SHA-256 beside it: publish yours so players
can compare. Updates are a new folder in its place; the game never
updates or downloads plugins.

`ddi --source-check` lists the installed plugins with their manifests and
digests, starts each, and prints what each declared, without a window.

The operating systems check downloaded programs, and the game does not
work around them: on macOS sign and notarize your executable, or the
player approves it once in System Settings; on Windows sign it, or the
player unblocks it; on Linux build for an old enough glibc, or
statically.

## Writing one

```rust
use ddi_source_sdk::*;

struct MySongs;

impl Source for MySongs {
    fn info(&self) -> Info {
        Info::new("my-songs", "1.0.0", [Capability::Search, Capability::Fetch])
    }

    fn search(&self, cx: &Context, query: SearchQuery) -> Outcome<Page> {
        cx.progress(Step::Searching, None, None, None);
        Ok(Page::default())
    }

    fn fetch(&self, cx: &Context, item: &str, out: &mut Fetch) -> Outcome<Delivery> {
        cx.check()?; // cancelled?
        out.file("My Song/song.ssc", b"...")?;
        out.file("My Song/song.ogg", b"...")?;
        Ok(out.files())
    }
}

fn main() {
    ddi_source_sdk::main(MySongs);
}
```

- Operations run at once, each on a thread of its own, up to four.
  Check `cx.check()` or `cx.cancelled()` in anything long, and end within
  five seconds of a cancel.
- Errors are values: return a [`Failure`](src/lib.rs) with a `FailCode`
  the game words in the player's language, and your own words as
  `detail`, shown as data in a fold. Never put a sentence where a value
  belongs.
- Your text (your name, filters' and choices' labels) comes as a map of
  language tags to strings, English required, at most 128 characters
  each (512 for an item's text). The game shows it as data, framed by its
  own words.
- Deliver a fetched item as streamed files (`Fetch::file`), a zip
  (`Fetch::archive`), files written into the cache folder the game gives
  when the item is over its memory budget (`Fetch::cache_dir`, then
  `Fetch::cached`), or where it already is on the player's disk
  (`Delivery::InPlace`). A fetch given a cache folder is answered
  `Fetch::cached` alone: the SDK refuses a file streamed into it, or
  another delivery, with why, before anything is sent (the game would
  stop your plugin for it). `Fetch::cached` counts every regular file in
  the folder, and so does the game: anything else there (a `__MACOSX`
  entry from an unzipped pack) is counted and passed over.
- `cx.dirs()` names a cache folder and a data folder of your own. The
  cache folder is a cache: the game may empty it (to keep its cache
  folder to the player's size, or by Clear now) in a run where no
  plugin has started, so keep in it only what you can fetch or make
  again; what must stay goes in the data folder.

### Songs you keep yourself

A plugin may keep songs in a store of its own instead of handing them
over (`managed`): declare the capability in your manifest and in
`Info`, with `reach = "keep"` (a song kept is the player's). The game
then gives you a store folder, `cx.store()` (in its data folder, as
`plugin-songs/<id>/`), and lists your songs in song select beside the
player's, under the ids you give them:

- `Source::snapshot` answers which songs your store holds now: for
  each, its id (letters, digits, `.`, `_` and `-`, at most 128
  characters, the same id every time, since the player's bests, offsets
  and hidden songs follow it), its folder relative to the store, and a
  pack. The game asks at its start and when you are switched on.
- A fetch that writes its songs into the store answers
  `Delivery::Managed` naming every song of the item: `songs`, the ids
  new or changed, and `unchanged`, the ids that were there already as
  they are (each id once, at most 256 in all). The SDK sends a whole
  snapshot first, so the game lists them at once, and refuses an id not
  in it. The game says what changed, and brings back any of them the
  player had hidden, as importing does.
- While it saves into the store, say `Step::Saving`; the SDK tells a
  game too old for it `Step::Converting`.
- The game reads every folder itself, as it reads a song folder of the
  player's, and takes a snapshot whole or not at all: a folder outside
  the store or reached through a link, one that is not there, an id
  named twice, and your plugin is stopped and your songs stay as last
  listed. Switched off or removed, your songs leave the list; the game
  deletes nothing in your store.
- A game too old for it is not offered the capability; the SDK leaves it
  out of your Hello, and your other capabilities work as before.

`crates/source-test-plugins/src/bin/example.rs` is a complete plugin over
generated songs, using every capability; `src/keeper.rs` there keeps a
small store of its own.

## Courtesy to the sites you read

The game cannot enforce any of this; your plugin can, and the players
and the sites are counting on it.

- **Make requests only when the player asks**: a search they typed, an
  item they chose. No crawling, no prefetching a catalog, nothing in the
  background.
- **Pace your requests per host**: one at a time, a second or more apart
  unless the site says otherwise; honor `429` and `Retry-After`.
- **Name yourself honestly** in your requests' `User-Agent`: your plugin,
  its version and the game, never a browser's.
- **Honor robots rules** for anything automated.
- **Be the site's own, or have its sanction.** The best plugin for a site
  is written by the site's maintainers; if you are not one, ask them.
- Keep what the site states of a song: its license and who to credit
  (`ItemMeta::license`, `ItemMeta::attribution`), and its page.
- Say how far its songs may go (`reach`, above) as the site wishes:
  `play` for a site that wants its songs played and nothing more.
