# The credits revamp (2026-12-11)

A design for the maintainer to decide. Only its stage 0 is built (round
CR0, 2026-12-11; section 8). It covers
item 4 of `docs/PLAN.md`'s "What comes next (the maintainer,
2026-11-25)". It proposes:

- three tiers over today's real entries;
- the information the sources lack, and where it would live;
- three shapes for the screen, with one recommended;
- small stages;
- the choices left to the maintainer (section 9).

Before the design, section 2 lists what is wrong or missing in today's
credits. That list matters more than the design.

Every statement about today was read in the code at `dev`'s tip of
2026-12-11 (commit `e10e299e1`). Sizes and counts come from the
generated files at that commit (`credits/CREDITS.md`,
`credits/THIRD_PARTY_RUST.md`, and `target/credits/credits.json` and
`credits-desktop.json` as `xtask gen-credits` last wrote them on
2026-12-07; the committed Markdown agrees with them).

## The request

The maintainer (2026-11-25, `docs/PLAN.md`, "What comes next", item 4):
"A credits revamp. Complete but not all at once: those directly
involved, those indirectly, and the tools, libraries and asset bases,
simple first with the detail on opening an item."

And on 2026-12-11: "let's do a design for the credits".

The visible questions recorded under the item:

- the screen is generated, and no source says whether an entry is
  direct or indirect involvement;
- the attribution CC BY asks for must stay reachable in the game
  (`docs/PLAN.md` section 8);
- the Rust libraries' licence texts must still ship;
- the privacy note's and the terms of use's folds live on the same
  screen.

## In short

- **Today**: the Credits screen is one long page, opened from the start
  menu.
  - It holds 257 top-level blocks and 119 things to press.
  - At 1280×720 it is about 8,750 pixels tall with every fold closed:
    about fifteen screens of its 580-pixel column.
  - On a phone 390 wide it is about 13,700 pixels: about eighteen
    screens.
  - It names people only inside works ("Beatucada — Kurio Prokos"),
    and never names who made the game.
- **Wrong or missing today** (section 2):
  - the web build ships the Iosevka font files without the OFL text,
    and the subsets lost their licence records;
  - the bundled songs' chart licence links point at a guidelines page
    instead of the licence;
  - the MPL-2.0 libraries are listed with no word on where their source
    is;
  - smaller display and record errors.
- **Obligations** (section 3): every licence in use, what its text
  asks, and where today's screen and the proposed one meet it. The
  design moves things; it drops none.
- **Tiers** (section 4):
  - (a) **Made by**: the people who made the game. The repository
    records only the maintainer as a person. The list is his to fill.
  - (b) **With the work of**: people whose own work the game includes:
    musicians, chart authors, artists, noteskin authors, the reader a
    voice learned from.
  - (c) **Built with**: tools, libraries and asset bases: fonts, the
    video decoder, code taken from other projects, Noto's emoji, the
    Rust libraries, the speech model, Twitch's mark.
  - Seven kinds of entry are judgment calls (4.3).
- **Data** (4.4): a small hand-written `credits/people.toml` for tier
  (a) and for names the sources spell several ways. Each entry gets its
  kind, from which the generator derives its tier. The generator
  refuses an entry with no tier and keys it does not know, as it
  refuses unknown keys today.
- **The screen**: recommended shape 2 (5.2):
  - a short first page, the three tiers and a last group for the game's
    own source, privacy note and terms;
  - one line per item, with who made it and its licence;
  - each item opens a page of its own with today's full detail.
  - About three screens at 1280×720 instead of fifteen.
  - Pictures (song banners, noteskin stills) are a later stage, and a
    choice.
- **Stages** (section 8): stage 0 fixes section 2's problems. Stage 1 is
  the data and the generator, with no visible change. Then the first
  page, then pictures, then the libraries' search.

## 1. What exists today

### 1.1 Where the credits come from

`cargo run -p xtask -- gen-credits` (`xtask/src/credits.rs`,
`xtask/src/rust_credits.rs`) reads:

- `assets/songs/<id>/PROVENANCE.toml` for each bundled song, and its
  simfile's `#CREDIT` tags for the authors of its playable charts;
- `assets/noteskins/dance/<name>/PROVENANCE.toml`, leaving out those
  marked `ours = true` (Infinito, the noteskin, and the
  `Peters-DDR-Note` compatibility name);
- `assets/announcers/<name>/<language>/PROVENANCE.toml`, each voice,
  with its `[[trained_on]]`;
- `assets/fonts/PROVENANCE.toml`'s `[[file]]` entries;
- `video/FFMPEG.toml`, for the video decoder and the components linked
  into it;
- `credits/THIRD_PARTY.toml`, code and data from other projects, each
  with the notice its licence asks to ship;
- `cargo tree` and `cargo metadata`, for the crates in the web build
  (the app and its Opus, SVG and MSD workers) and in the desktop
  binary (with the video helper, and the importer feature's additions),
  with their licence texts;
- `site/seo/metadata.toml`, for the site's address in `CREDITS.md`.

It does **not** read `REUSE.toml`. `docs/PLAN.md` (item 4 and section 8)
and `xtask/src/main.rs`'s comment say it does. `REUSE.toml` and the
provenance records are kept in step by hand, and `reuse lint` checks
only `REUSE.toml`'s side.

It writes:

- `credits/CREDITS.md` (80,455 bytes) and `credits/THIRD_PARTY_RUST.md`
  (337,440 bytes): committed, checked fresh by CI
  (`deploy.yml`, `gen-credits --check`);
- `target/credits/credits.json`, the web's, with the web build's
  crates;
- `target/credits/credits-desktop.json`, the desktop's, with its own
  crates.

The JSON's schema is `ddi_library::credits`. The Rust part is
`ddi_ui::screens::credits::RustCredits`.

Licences of crates are held to an allowlist
(`rust_credits::ALLOWED`); a crate outside it fails the generator.

### 1.2 The screen

`ddi_ui::screens::credits::doc` lays the JSON out as a `PageDoc` (the
page blocks of `screens/page.rs`: headings, text, muted text, links,
folds, mono text). In order:

1. A paragraph about the game's licence and the third-party works, and
   a link to the game's source.
2. Two folds: **Privacy** and **Terms of use**, the same text as the
   site's `privacy.html` and `terms.html`, in the UI's language.
3. **Songs**: each a subheading "Title — Artist", its source link and
   commit, a link per part (music, charts, graphics: holders and SPDX
   id), the chart authors from `#CREDIT`, what was left out and what
   was changed.
4. **Noteskins**: the same for each of nine skins.
5. **Announcers**: each voice, what made it (the speech model, its
   revision), its licence, and what its voice learned from.
6. **Fonts**: a line and a source link for each of eleven files.
7. **Video decoder**: FFmpeg's paragraph, links to its source, release
   and tag, the components, the licence texts, and the configure flags
   folded.
8. **Code from other projects**: fifteen entries, each with what it is,
   holders, commit, source, licence, and its notice folded.
9. **Rust libraries**: a paragraph, then two folds: the list of crates,
   and the licence notices, each notice folded again.

Who opens it:

- the start menu's **Credits** (the fourth of Freeplay, Battle,
  Settings, Credits, Quit);
- the web's `#/credits` (`crates/web/src/components/page_routes.rs`);
- desktop's `--screen credits` (`ddi_desktop::shell::credits_screen`).

Song select's Credits link went earlier
(`crates/ui/src/screens/tests.rs` checks that it is gone).
`docs/PLAN.md` section 8 still says the screen is linked from song
select's footer.

Settings → General's Privacy and Terms rows, the multiplayer home's
footer and a room's upload notice open the site's pages, not these
folds (`credits::privacy_url`, `terms_url`).

Song select shows each bundled song's one-line credit ("Kurio Prokos ·
CC BY-SA 4.0", the `credit` field of its `PROVENANCE.toml`) beside the
song. That is attribution near the work, and it stays.

### 1.3 Counts

| What | Count | Where from |
|---|---|---|
| Bundled songs | 4 (Beatucada, Into My Dream, Some Things Must (OutFox Edit), Sweeteners), all from OutFox Serenity | `assets/songs/` |
| Their licensed parts | 12 (music, charts, graphics each) | `[[licenses]]` |
| Chart-author lines from `#CREDIT` | 21 lines, 13 distinct strings | the simfiles |
| Noteskin folders | 11; 9 credited, 2 ours (`ours = true`) | `assets/noteskins/dance/` |
| Announcer packs / voices | 1 / 2 (English, Japanese); 1 `[[trained_on]]` (the Japanese voice's CC BY 3.0 readings) | `assets/announcers/Clank/` |
| Font files | 11: 8 Iosevka (one IosevkaCustom, seven Iosevka Term), 3 Noto Sans CJK JP | `assets/fonts/PROVENANCE.toml` |
| Video decoder | FFmpeg 9.0.2 and 3 components (zlib, wasi-libc, compiler-rt builtins) | `video/FFMPEG.toml` |
| Code and data from other projects | 15 entries | `credits/THIRD_PARTY.toml` |
| … of which StepMania | 3 (5.1 noteskin files, 5.1's radar values, 3.9 metrics) | |
| … danoniplus | 2 (the DanOni noteskin's masks and behavior, the key tables) | |
| … Noto | 3 (a glyph of Noto Sans CJK JP, and Noto Sans and Noto Sans Math in the importer's worker) | |
| … others | Twitch's Glitch, the dancing hand's assets, Etterna's MinaCalc, Noto Emoji, its flags, the flags of Afghanistan and of Mauritania | |
| Noto Emoji images | 3,750, plus 262 flags (43 CC0, 2 CC BY-SA 4.0, the rest public domain) | `assets/emotes/noto/` |
| Rust crates, web | 172, with 81 notices | `credits.json` |
| Rust crates, desktop | 367, with 172 notices | `credits-desktop.json` |
| Notices in `THIRD_PARTY_RUST.md` | 179, both builds | |
| Crates by licence used under, both lists | MIT 424, Apache-2.0 55, MPL-2.0 18, Unicode-3.0 16, BSD-3-Clause 8, Zlib 5, MIT AND Unicode-3.0 4, ISC 3, BSL-1.0 2, BSD-2-Clause 2, two combined | `THIRD_PARTY_RUST.md` |
| Distinct holder strings across songs, skins, voices, code and fonts | 42 | |
| Licence texts in `LICENSES/` | 14 files | |

Things the records name but the credits do not show:

- the title's Dosis font: `assets/title/PROVENANCE.toml` names it with
  its OFL notice, and the generator does not read that file;
- the tools whose output ships: Kokoro-82M is shown, as the announcers'
  "made with". The others appear only inside modification strings and
  comments: fonttools, uharfbuzz, ttf-parser, rsvg-convert, oxipng,
  sips, SkinCraft, Blender, ffmpeg's libmp3lame encoder, the misaki,
  pyopenjtalk and UniDic phonemizers, and SoundCraft for the announcer
  studio's filter responses.

### 1.4 How long the screen is

Measured by laying out `credits.json` with the page's own rules:

- the column is 880 wide at 1280×720, 580 tall between header and
  footer;
- text is 14 px with 6 px between lines, muted text 13 px, a link's
  line 24 px, a fold's 26 px;
- the measure is `look::mono_width`'s half an em a Latin character.

| | 1280×720 | Phone, 390×844 upright (column 366) |
|---|---|---|
| Height, every fold closed | about 8,750 px (about 15 screens) | about 13,700 px (about 18 screens) |
| Text lines, folds closed | 351 | 595 |
| Things to press (links and folds) | 119 | 119 |
| Where Songs, Noteskins, Announcers, Fonts, Video, Code, Rust libraries start | 144, 1,324, 3,754, 4,124, 5,151, 5,544, 8,587 px | 204, 2,018, 6,533, 7,063, 8,554, 9,119, 13,462 px |
| The web's crate list unfolded | about 3,960 px more | |
| Every Rust notice unfolded, web / desktop | about 54,000 / 106,000 px (2,859 / 5,547 lines of notice text) | |
| Every copied code's notice unfolded | about 12,100 px | |

The noteskins alone take 2,430 px at 1280×720, because each lists its
files left out and changes in full.

### 1.5 Size, and when it loads

`credits.json` (web):

| | Raw | gzip -9 |
|---|---|---|
| The whole file | 256,363 B | 40,693 B |
| The Rust part | 178,537 B | 24,393 B |
| … the notices' texts alone | 139,185 B | |
| Code from other projects | 54,445 B | 9,959 B |
| … the notices' texts alone | 36,974 B | |
| Songs, noteskins, announcers, fonts, video together | 27,205 B | about 7,700 B |

- The web fetches it when the Credits page is created
  (`PagePage::create`, `fetch_text("credits/credits.json")`), never at
  boot and never in the wasm.
- Desktop reads `credits-desktop.json` (432,345 B; its Rust part
  357,513 B) from the assets folder when the screen opens.
- The licence texts themselves are about 105 KB in `LICENSES/`. Desktop
  packages copy that folder, `CREDITS.md` and `THIRD_PARTY_RUST.md`
  beside the executable (`tools/package/package.py`). The web serves
  none of `LICENSES/`.

## 2. What is wrong or missing today

Found while reading today's credits. None of them is fixed in this round.

1. **The OFL text does not travel with the fonts on the web, and
   Iosevka's subsets lost their licence records.**
   - The OFL (condition 2, `LICENSES/OFL-1.1.txt`) lets the fonts be
     redistributed "provided that each copy contains the above
     copyright notice and this license". That may be a separate file
     or the font's own metadata.
   - The web serves four Iosevka Term files and three Noto Sans CJK JP
     files in `fonts/` (`site/index.html`), and embeds IosevkaCustom in
     the wasm. It serves no OFL text.
   - Read from the files' `name` tables:
     - all eight Iosevka subsets keep only records 0 to 6 (copyright,
       names, version). They lost record 13 (the licence description)
       and record 14 (the licence URL). `pyftsubset` keeps 0 to 6 by
       default; the Noto cuts were made with `--name-IDs="*"` and keep
       both.
     - The Iosevka files served on the web therefore carry the
       copyright notice but neither the licence nor a pointer to it.
   - The Credits screen names a font's licence as "OFL-1.1", with a
     link to the font's source but none to the licence, and no text.
   - Desktop packages ship `LICENSES/OFL-1.1.txt` beside the game, so
     this is the web's gap. A fix: serve the OFL text beside `fonts/`,
     show it from the fonts' entries, and cut future subsets with every
     name record.
2. **The bundled songs' chart licence links do not point at the
   licence.**
   - Every song's "charts" part is CC BY 4.0. Its link goes to
     `https://projectoutfox.com/serenity-guidelines`, the part's `url`
     in each `PROVENANCE.toml`.
   - CC BY 4.0 §3(a)(1)(C) asks to "indicate the Licensed Material is
     licensed under this Public License, and include the text of, or
     the URI or hyperlink to, this Public License".
   - The page shows the licence's SPDX id as text, so it is
     "indicated". Whether the guidelines page counts as "a resource
     that includes the required information" (§3(a)(2)) was not checked
     (no network in this round).
   - The safe fix is both links: the licence's and the guidelines'.
3. **The MPL-2.0 libraries do not say where their source is.**
   - MPL-2.0 §3.2(a) asks a distributor of the executable to "inform
     recipients of the Executable Form how they can obtain a copy of
     such Source Code Form".
   - Symphonia's crates (web and desktop) and `option-ext` (desktop)
     are MPL-2.0. The credits give their name, version and licence
     text, but no address, though the generator already collects each
     crate's `repository`.
   - A line saying they come unmodified from crates.io, or each crate's
     own link, would meet it.
4. **The dancing hand's entry reads wrongly on the screen.**
   - Its `commit` field holds "Human Base Meshes v1.4.1; local
     adaptation 399a1c02". The screen cuts a commit to ten characters,
     so it shows "commit Human Base".
   - Its licence link is labelled "MIT AND CC0-1.0 AND CC-BY-4.0" but
     goes to CC0's page alone. The notice text, folded under it, does
     carry the CC BY 4.0 link.
5. **The desktop's video decoder paragraph describes the web's build.**
   - The desktop wording says the module "is built by video/build.sh".
     The desktop helper is built by `video/build-native.sh`.
   - The folded flags are the web module's `configure`, not the
     helper's `native_configure`.
   - `CREDITS.md` gives both correctly.
6. **Chart authors are spelled as the files spell them, and three are
   in no record but the simfiles.**
   - DJGRS (Beatucada's pump charts), Kaede and Ario (Some Things Must's
     pump charts) appear in the `#CREDIT` lines. They are not in the
     songs' "charts" holders, nor in `REUSE.toml`'s annotations.
   - "-YOSEFU- in a Dream" and "Jack5 (edit DanielRotwind)" are tag
     texts, not names.
   - The screen shows each chart as the generator formats it,
     "dance-single Challenge 11": a layout id and the difficulty's code
     name. It is not the words song select uses, and not translated.
7. **Dosis is not credited.**
   - The start menu's title, the header's wordmark and the web loader's
     art are shaped from Dosis (`assets/title/PROVENANCE.toml`, with
     its OFL notice in `tools/title-design/fonts/`).
   - Shaped artwork is probably "a document created using the Font
     Software" (OFL condition 5), so the OFL's conditions likely do not
     reach it.
   - But the glyph of 語 cut from Noto Sans CJK JP
     (`assets/ui/language.svg`) is credited as OFL with its notice. The
     two are treated differently. Crediting Dosis costs one line.
8. **Two shipped files have no provenance record.**
   - `assets/announcer-filters/eq.wav` and `space.wav`, the studio's
     Stadium responses, fall under `REUSE.toml`'s default annotation
     (MIT, the maintainer's).
   - Where they came from is written only in
     `tools/announcer-design/README.md`: captured from SoundCraft
     0.20.1, "generated filter data; no SoundCraft DSP source is used".
   - No licence obligation is evident. A record beside them would let
     the credits name the tool.
9. **Small wording drift.**
   - The web's Rust paragraph says "the web app (with its Opus
     decoder)", and `THIRD_PARTY_RUST.md`'s heading "the app and its
     Opus and SVG workers". The list also holds the MSD worker's
     crates.
   - The importer's two Noto entries show on the web too, where there
     is no importer.
   - Song `PROVENANCE.toml` files refuse unknown keys in `[source]` and
     `[[licenses]]`, but not at their top level (`xtask/src/songs.rs`).
     Noteskins and announcers refuse them everywhere.

## 3. What each licence obliges

From the texts in `LICENSES/` (and, for the licences only crates or the
decoder use, the texts the generator ships with them).

"Reachable in the game" has meant, since `docs/PLAN.md` section 8:

- from the game's own screens, on both shells, without the repository;
- the Credits screen generated from the records, with the title,
  creator, source, licence with its link, chart authors and changes;
- and the notices themselves where a licence asks for its text.

| Licence | Used by today | What its text asks | Where today | Where in the design |
|---|---|---|---|---|
| MIT | the game; danoniplus's tables and noteskin, Etterna's MinaCalc, the hand's rig; 424 crate uses | the copyright notice and the permission notice "in all copies or substantial portions" | each entry's Notice fold (filled from `LICENSES/MIT.txt` with its holders); the Rust notices | the item's page: its Notice; the libraries' page |
| LicenseRef-StepMania (MIT-style) | StepMania's noteskin files, radar values, 3.9 metrics; Delta's later edits | the notices "in all copies of the Software" **and** "in supporting documentation" | Notice fold | the item's page: its Notice (the in-game credits are the supporting documentation) |
| Apache-2.0 | Alpha-Arrows' images, Dake, Noto Emoji's images; 55 crate uses; Kokoro-82M (not shipped) | §4(a) a copy of the licence to recipients; §4(b) changed files say so; §4(c) keep notices; §4(d) a NOTICE file's attributions where there is one | the skins' and emoji's `LICENSE` files ship in their folders on both shells; Dake's `NoteSkin.lua` carries its change notice; the screen links apache.org; crates' NOTICE files are among the Rust notices | the same files; the item's page links the licence and shows the folder's `LICENSE` as its Notice |
| BSD-2-Clause, BSD-3-Clause | 10 crate uses (rusty-opus, tiny-skia, …) | binary redistribution reproduces the notice, conditions and disclaimer "in the documentation and/or other materials"; BSD-3 forbids using the names to endorse | Rust notices | the libraries' page |
| ISC, Zlib, BSL-1.0, 0BSD, MIT-0, Unicode-3.0 | crates; zlib in the video decoder | ISC and Unicode-3.0: the notice with copies (Unicode: or in associated documentation); Zlib: no misrepresentation, altered sources marked; BSL-1.0 and 0BSD/MIT-0: nothing for a binary | Rust notices; the decoder's licence texts | the libraries' page; the decoder's page |
| MPL-2.0 | Symphonia (web, desktop), `option-ext` (desktop) | §3.2(a): the source available, and recipients told how to get it; §3.1 the licence's terms named | the licence text; **no source address** (section 2, 3) | the libraries' page: each crate's line with its source |
| LGPL-2.1-or-later | FFmpeg in the web's decoder module and desktop's helper | the licence text, the library's source, the means to relink with a changed library | the web serves the source tarball and the notices beside the module; desktop packages ship the helper's notice, FFmpeg's and zlib's source archives and the helper's own source; the screen links them | the decoder's own page, its text per platform (and section 2, 5 fixed) |
| OFL-1.1 | Iosevka, Noto Sans CJK JP, 語's outline, the importer's Noto Sans and Noto Sans Math | condition 2: each copy carries the copyright notice and the licence (a file or readable metadata); condition 1: not sold alone; condition 3: reserved names (none here) | named, no licence link or text on screen; the text ships on desktop only (section 2, 1) | the fonts' page shows the OFL text as its Notice; the web serves it beside `fonts/` |
| CC BY 3.0 | Delta; Sweeteners' music; Some Things Must's graphics; the readings the Japanese voice learned from | §4(b): keep copyright notices intact; the author's name; the title; the URI the licensor specifies; for an adaptation, a credit saying so | entries with name, title, source and licence links, changes (Delta's center images listed as changes); the songs' `credits.txt` files ship intact | the item's page, every line kept |
| CC BY 4.0 | the songs' music, charts, graphics; the hand's chart reference | §3(a)(1)(A): the creators, a copyright notice, notices referring to the licence and its disclaimer, a link to the material; (B) say if modified, keep earlier notes of changes; (C) the licence's text or link; §3(a)(3): remove the credit if the licensor asks | entries as above; the charts' licence link is the guidelines page (section 2, 2) | the item's page, with the licence's own link added |
| CC BY-SA 4.0 | Beatucada's music; the flags of Afghanistan and Mauritania | as CC BY 4.0; an adaptation shared under BY-SA (the flags' renders are, as their record says) | as above | the item's page; the emoji page lists the two flags by name |
| CC0-1.0, Unlicense, LicenseRef-PublicDomain | the announcers (ours); Peter Lawrence's skins; JangaFX's explosion; the hand's CC0 references; 43 flags (CC0); 217 flags (public domain) | nothing; credited as a courtesy | credited | credited, the same |
| LicenseRef-Twitch-Brand | Twitch's Glitch beside Settings' Twitch access | no licence; Twitch's guidelines: the trademark line, no implied affiliation, the mark unaltered | its entry carries the trademark line and the no-affiliation sentence | its own item, its text verbatim, the mark never drawn as a picture in the credits |

What no licence asks but the repository does by convention
(`AGENTS.md`, "Licensing and attribution"):

- each change recorded with its exact command;
- what was left out;
- the pinned commit;
- the date retrieved.

The design keeps all of them, at the Advanced level where they are
technical (5.2, "Basic and Advanced").

## 4. The three tiers

### 4.1 The rule proposed

- **(a) Made by**: a person who did work for this game: wrote its code
  or art, made its own assets, tested it, reviewed its translations.
  Their own works in the game are listed under their names.
- **(b) With the work of**: a person or group whose own creative work
  is in the game, but who did not make it for the game. Their names
  and the work show in the first line; the licence is on the item's
  page.
- **(c) Built with**: tools, libraries, code and asset bases: projects
  and collections the game takes from or is made with, credited by the
  project's name, with the people inside the detail.

### 4.2 Today's entries sorted

| Kind of entry (today) | Count | Tier | Why |
|---|---|---|---|
| The game's code, design, theme, title art, icon, keycaps, controllers' art, generated backgrounds | 1 holder in `REUSE.toml` | (a) | the maintainer's own, under the default annotation |
| Infinito, the noteskin; the Lua, centers and changes added to six skins by others | 1 skin `ours = true`, and MIT parts of 6 skins (Alpha-Arrows, Dake, DanOni, Delta, Peters-DDR, Peters-DDR-Vivid) | (a) as works; the skins themselves (b) | `PROVENANCE.toml` holders name the maintainer for these parts |
| The announcers, Mr. Clank and ガキンさん | 2 voices | (a) as works | CC0, the maintainer's (`author`, holders) |
| The dancing hand's rig, morphs and calibration | 1 part of a code entry | (a) as work | `assets/hand/NOTICE.txt` |
| Bundled songs: musicians, chart authors, graphic artists | 4 songs, 12 parts, 13 chart-author strings | (b) | their own work, made for OutFox Serenity, not for this game |
| Noteskins by others: Aozora Tori, Peter Lawrence, hanubeki, tickle, shakesoda | 9 skins | (b) | the same |
| The reading the Japanese voice learned from | 1 | (b) | a person's voice, credited by the corpus's licence |
| Fonts: Iosevka, Noto Sans CJK JP, Dosis (once credited) | 11 files, 3 families | (c) | type families used as a base for the UI |
| The video decoder: FFmpeg, zlib, wasi-libc, compiler-rt | 1 + 3 | (c) | libraries |
| Code taken from other projects: StepMania (3), danoniplus (key tables), Etterna's MinaCalc | 5 entries | (c) | code and data, credited with notices |
| Noto Emoji and its flags | 4 entries, 4,012 images | (c) | an asset base |
| The hand's CC0 references (Dan Ulrich's mesh, MZiemys' bones), JangaFX's explosion | parts of 2 entries | (c) | asset bases from collections (Blender's demo files, Blend Swap, JangaFX's free VDBs) |
| Rust crates | 172 web, 367 desktop | (c) | libraries |
| The importer's runtime (desktop): Ruffle and its crates, Noto Sans and Noto Sans Math | 2 entries; its own notices in its bundle | (c) | a library bundle, desktop only |
| Kokoro-82M and the phonemizers | the announcers' "made with" | (c) | tools whose output ships |
| Other tools whose output ships (1.3's list) | not shown today | (c), if named | tools |
| Twitch's Glitch | 1 | (c), as a mark | a trademark, not a work credited by licence |
| OutFox Serenity, as the collection the songs come from | named in each song's source | (c) | an asset base; its contributors also appear as holders |

### 4.3 Judgment calls

1. **The bundled songs' authors: (b) or (a)?**
   - They are the game's most visible content.
   - Their work was not made for it.
   - Proposed (b), shown first in it.
2. **Noteskin authors whose skins the game changed (Delta's center,
   Peters-DDR's raster extensions).**
   - Proposed (b) for the original work.
   - The changes go to (a), under the maintainer's works.
3. **Font designers: (b) as people, or (c) as asset bases?**
   - Iosevka is one person's work.
   - Noto is a project.
   - Proposed (c) for both, the designer named on the item.
4. **StepMania, Etterna and danoniplus.**
   - Their code is copied (c).
   - The game also plays their formats and rules. A short line naming
     the projects it builds on could stand at the top of (b) or (c).
   - Proposed: (c) only. The game's format support is not a credit.
5. **The reader the Japanese voice learned from.**
   - (b) as a person whose voice is in the model's output.
   - Or (c) under the speech model.
   - Proposed (b).
6. **The hand's CC0 references.**
   - (c) as asset bases.
   - Or (b) as artists.
   - Proposed (c), the artists named on the item.
7. **Coding assistants.**
   - The repository's history records a commit author named "Codex"
     (253 of the 4,651 commits without merges, on all branches). Its instructions for agents are
     `AGENTS.md` and `.claude/`.
   - Whether these are named at all, and where ((a) roles, or (c)
     tools), is the maintainer's call.
   - Proposed (c) tools if named.

### 4.4 What the sources do not carry, and where it would live

| Missing | Today | Proposed home |
|---|---|---|
| An entry's tier | nowhere | derived from its kind in the generator (a table in `xtask/src/credits.rs`); an entry of `THIRD_PARTY.toml` gains a required `kind` (`code`, `data`, `art`, `font`, `model`, `mark`, `library`), since its entries are mixed |
| Who is in (a), and their roles | nowhere; only the maintainer appears, as a holder | `credits/people.toml`, hand-written: each person an `id`, a shown `name`, `roles` from a fixed list, an optional `link`, an optional `order` |
| One person, several spellings | holder strings and `#CREDIT` tags as written ("2018 tickle" and "tickle"; "Adobe" and "2014-2021 Adobe (…)") | `people.toml`'s `also = [...]`: the strings that mean them. The credits still show the source's own words on the item, as the licences ask ("in any reasonable manner requested by the Licensor"). The people list uses the shown `name` |
| A person's link | only the work's source repository | `people.toml`'s `link`, only where the person gives one |
| Credit as, or not at all (CC BY 4.0 §3(a)(3)) | nowhere | `people.toml`'s `credit_as`, and `omit = true` for a licensor's request; the generator then leaves the name off every entry |
| Which build an entry is in | implied (the importer's entries show on the web) | `platforms = ["desktop"]` on an entry; the web's JSON leaves it out |
| Structured chart credits | preformatted strings ("dance-single Challenge 11") | the chart's layout, difficulty and meter as fields, worded by the screen in the UI's language |
| Tools whose output ships | in free-text modification strings | `credits/tools.toml`, or `[[tool]]` tables in `people.toml`: name, what it made, link, licence where relevant |
| Dosis, the filter responses | `assets/title/PROVENANCE.toml` (unread); a README | read by the generator; a `PROVENANCE.toml` for `assets/announcer-filters/` |
| A picture for an item | songs: `banner` in `PROVENANCE.toml`; skins: none, but the game draws stills of any skin | no new data |

The generator's checks:

- every entry resolves to a tier;
- every `THIRD_PARTY.toml` entry has a known `kind`;
- unknown keys are refused everywhere, including song
  `PROVENANCE.toml`'s top level;
- every `also` string in `people.toml` is found in some record, so the
  file cannot go stale;
- every tier (a) person has at least one role from the list;
- `platforms` holds only `web` and `desktop`.

What stays generated: everything else, as today, from the same records.
`people.toml` holds no third party's credit text.

### 4.5 For the maintainer to fill

The people directly involved are the maintainer's to name. Nothing
below is filled in.

```toml
# credits/people.toml — tier (a), "Made by". TO BE FILLED BY THE
# MAINTAINER. Roles from the list below; order as he wants them shown.

# [[person]]
# id = ""
# name = ""          # as shown
# roles = []         # e.g. ["development"]
# link = ""          # optional
```

The roles the repository's own records suggest, as a starting list:

- **development** (the code: `REUSE.toml`'s holder);
- **design and art** (the theme, the title, the icon, Infinito (the noteskin), the
  keycaps and controllers: their records and tools);
- **announcers** (the two voices: their `author`);
- **the dancing hand** (its rig and calibration: `assets/hand/NOTICE.txt`);
- **testing** (`AGENTS.md`: the maintainer tests by hand in Firefox and
  Safari);
- **translation review** (`locales/*/reviewed.toml`: the Japanese
  reviews recorded so far are all `by = "agent"`, none `human`);
- **charts** (none of the bundled charts is the game's own today;
  listed because the editor exists);
- **hosting**: the services the game and its sources rely on (GitHub
  for the source and the site, the private server). Proposed for
  tier (c), not (a).

## 5. The screen

### 5.1 Three shapes

**Shape 1: one page, folded by tier.**

Today's page regrouped:

- a heading for each tier;
- each item one fold, its line "name — who · licence";
- unfolded, today's blocks for that item.

```
CREDITS                                    (sketch, not the look)
  Made by
    ▸ (the maintainer's names and roles)
  With the work of
    ▸ Beatucada — Kurio Prokos · music, charts, art
    ▸ Into My Dream — Lagoona (Andreas Viklund) · …
    ▸ Delta — shakesoda · noteskin
    …
  Built with
    ▸ Fonts: Iosevka, Noto Sans CJK JP, Dosis
    ▸ Rust libraries (172)
    …
  ▸ Privacy   ▸ Terms of use
```

- First seen at 1280×720: the tiers and most of (b); the page an
  estimated 1,200 px tall, folds closed.
- Phone: the same, one column, about two screens.
- Gains: the smallest change; nothing new to build (page blocks and
  folds); keyboard, pad and touch as today.
- Costs:
  - an item's detail opens inside the list and pushes the rest down;
  - two open items make it long again;
  - no place for pictures;
  - nothing can link to one item (a song's credits from song select,
    item 5's "now playing").

**Shape 2: a short index, each item its own page (recommended).**

- The first page lists the three tiers and a last group, "This game"
  (its source and licence, Privacy, Terms of use).
- Each item is one row (the page's `Entry` block: a line, a muted
  line under it): its name, who made it, and its licence's name.
- Pressing a row opens the item's own page, with today's full detail
  for it.
- Back returns to the same row.

```
≡  DITO DITO INFINITO | CREDITS             (sketch, not the look)

  MADE BY
    (names and roles: the maintainer's list)                      ›
  WITH THE WORK OF
    Beatucada                                                      ›
      Kurio Prokos, Timo Kitsune and others · CC BY-SA 4.0, CC BY 4.0
    Into My Dream                                                  ›
      Lagoona (Andreas Viklund), -YOSEFU- and others · CC BY 4.0
    …
    Delta (noteskin) · shakesoda · CC BY 3.0                       ›
    ガキンさん's voice learned from · TV Nishinippon · CC BY 3.0   ›
  BUILT WITH
    Fonts · Iosevka, Noto Sans CJK JP, Dosis · OFL                 ›
    Video decoder · FFmpeg 9.0.2 · LGPL 2.1 or later               ›
    Code from other projects · StepMania, danoniplus, MinaCalc     ›
    Emoji · Noto Emoji and flags                                   ›
    Rust libraries · 172                                           ›
    Twitch's logo · a trademark                                    ›
  THIS GAME
    Source · MIT      Privacy      Terms of use
```

- An item's page (a song) shows, in order:
  - its banner, in stage 3;
  - the title and artist;
  - a line for each part: what, who, its licence linked;
  - the chart authors by chart, in song select's words;
  - its source;
  - what was changed and left out.
  - At Advanced also its commit, folder and date retrieved.
  - "Go to the song" is a choice (9, item 12).
- First seen at 1280×720: (a), and (b) from the top. The index an
  estimated 1,700 px tall: about three screens (to be measured in
  stage 2).
- Phone: one column, about five screens.
- Gains:
  - the first page is the "simple first" the request names;
  - opening an item is the detail;
  - an item's page can be opened from elsewhere, from song select's
    song or from item 5's "now playing" later, without designing that
    now;
  - the page blocks exist, so it needs no new widget;
  - pictures can come later on the item's page and the index.
- Costs:
  - a screen more to keep (the index and the item pages are both
    `PageDoc`s);
  - Back from an item must return to its row (the page keeps its focus
    as Settings' sections do).

**Shape 3: a roll.**

- The names scroll up, tier by tier, as a film's end credits do.
- Any press stops it.
- "Details" opens shape 2's index behind it.
- Reduced motion shows the roll as still pages.
- First seen: the first names moving on the theme's ground.
- Phone: the same, narrower.
- Gains: it reads as an ending; it suits a menu with music (item 5).
- Costs:
  - it is a presentation over shape 2, not instead of it: the
    obligations still need the index and the item pages;
  - silent, it is slow to read;
  - with music, it is item 5's design;
  - it moves, which reduced motion must stop.

### 5.2 Shape 2 in detail

**The first page.**

- The header as every screen's: Back, the wordmark, "CREDITS".
- One line about the game's licence, then the tiers.
- (a) "Made by" lists the names from `people.toml` with their roles,
  each row opening the person's page: their works in the game and
  their link.
- (b) "With the work of":
  - each song (its title, its people, its licences);
  - each noteskin by others;
  - the voice's readings.
- (c) "Built with":
  - the fonts (one item for all three families);
  - the video decoder;
  - the code from other projects (one item, its page listing each);
  - the emoji;
  - the Rust libraries (one item, its count);
  - on desktop, the song importer's runtime;
  - the tools whose output ships, if named (9, item 14);
  - Twitch's mark.
- "This game": the source with its licence's name (MIT), Privacy,
  Terms of use. Each of the last two opens a page with today's fold's
  text.

**An item's page** holds today's blocks for that entry, with:

- a song's chart lines worded as song select words them;
- every licence's name linked to the licence itself (section 2, 2's
  guidelines link kept beside it);
- the notice shown under "Notice", folded where it is long;
- for fonts, the OFL text;
- for the Rust libraries:
  - the list, a row per crate with its version, licence, the licence
    used under where it offers a choice, and its source;
  - a row opens its notice;
  - the notices also listed once each, as today;
  - a search field over the list in stage 4;
- for the video decoder: its paragraph for the shell it is on, with
  that shell's flags;
- for Twitch's mark: its text, verbatim.

**Keyboard, pad and touch**, following `AGENTS.md`'s menu conventions:

- arrows (and W A S D, the number pad) move between rows;
- Enter, Space or a pad's South opens a row;
- Escape, Backspace or East goes back, to the row it came from;
- shoulders jump between the tiers (sections), as they change Settings'
  sections;
- West opens More where an item has more than one action (its page's
  links, "Go to the song");
- a tap opens a row; the page scrolls by drag;
- links open as today: the web in a new tab from the press, desktop in
  the system browser.

**Search.**

- None on the first page: about forty rows.
- On the libraries' page, a filter field (the page's `Field` block)
  over 172 or 367 crates, in stage 4.

**Privacy and Terms.**

- They stay reachable from Credits, as the last group's rows. This is
  one place in the game for all of its legal text, readable offline on
  desktop.
- The rows of Settings and the multiplayer home keep opening the site's
  pages.
- Moving them out of Credits is a choice (9, item 7).

**Reduced motion.**

- Rows and pages come in as every page does, settling at once under
  reduced motion.
- Nothing on the index moves.
- A roll, if built, is pages.

**Basic and Advanced** (`docs/plans/ui-levels.md`; `locales/README.md`,
"Two wordings").

- The same items at both levels: the credits are not settings, and an
  obligation is never Advanced-only.
- Basic shows on an item's page:
  - who made it;
  - the title;
  - the licence's name, with its link;
  - the source link;
  - what was changed, as the record says it;
  - the notice.
- Advanced adds the technical lines:
  - commits, folders and dates retrieved;
  - the files left out;
  - SPDX expressions beside licence names ("MIT OR Apache-2.0, used
    under MIT");
  - the decoder's configure flags;
  - the `THIRD_PARTY.toml` file lists.
- Words:
  - names, titles, licences' names, notices, and the records'
    modification and exclusion strings are data (`UiText::data`), as
    today;
  - the tiers' names, the labels and the sentences are messages in
    `pages.ftl`, in English and Japanese, with `.advanced` wordings only
    where Basic's plain words differ ("what was changed" against
    "modifications");
  - the tiers' names above ("Made by", "With the work of", "Built
    with", "This game") are sketches; their words, and Japanese's, are
    decided with the messages.

**Pictures (stage 3, a choice).**

- A song's banner on its row and page: already served, the same files
  song select draws.
- A noteskin's still: its receptors and a few notes, drawn by the stills
  service Settings uses (`ddi_shell::stills`).
- On a phone's browser the stills service runs only while Settings
  shows (`chooser_stills::small`). There the skins keep their words.
- The voices' items stay words: the credits stay silent.
- Twitch's mark is never drawn on the credits.

**Item 5 later.**

- Item 5 is music on the main menu.
- The song's credit entry, keyed by its library id (`SongCredit::id`),
  gives a "now playing" line ("Title — Artist · licence") and a page
  to open.
- That is all this design provides for it.

### 5.3 What it costs on the web

- **The wasm**: a few dozen new messages in two languages and one more
  page; no new crate, no new widget.
- **The first fetch**: as today, `credits/credits.json` when Credits
  opens (40.7 KB gzip, 256 KB raw), never at boot.
  - The new fields (tiers, kinds, people, structured charts, platforms)
    add an estimated few kilobytes.
  - The Rust notices are 139 KB of it raw (24 KB gzip for the whole
    Rust part).
  - Splitting them into a second file fetched only when the libraries'
    page opens would save about 24 KB gzip on the first fetch. That is
    small; it is a choice (9, item 13).
- **Pictures**: four banners already cached by song select; one still
  per skin row, drawn by the stills service under its existing budget,
  on desktop and wide screens only.
- **The OFL text** served beside `fonts/`: 4 KB (section 2, 1).
- **Desktop**: reads `credits-desktop.json` (432 KB) from disk on
  opening, as today.

## 6. What stays as it is

- `credits/CREDITS.md` and `credits/THIRD_PARTY_RUST.md`: generated,
  committed, checked fresh in CI (`gen-credits --check`), their
  structure unchanged unless the maintainer wants them regrouped by tier
  (9, item 15).
- The records: `PROVENANCE.toml` beside every bundled song, skin,
  voice, the fonts and the emoji; `credits/THIRD_PARTY.toml` for code
  and data; `REUSE.toml` and `reuse lint`.
- The licence allowlist for crates, and its failing the generator.
- The web's and desktop's separate JSON, each with its own build's
  crates.
- Song select's one-line credit beside each bundled song.
- Twitch's mark: its own licence reference, its text and trademark line
  verbatim, never altered or faded, shown only where the maintainer
  decided.
- The privacy note's and terms' texts, and their pages on the site.

## 7. What it does not do

- Name anyone the maintainer has not named for tier (a).
- Fetch avatars or pictures of people, or anything from the network.
- Change any licence, record or third-party credit text. (Section 2's
  fixes add links and records; they remove no attribution.)
- Translate names, titles, licences, notices or the records'
  modification strings.
- Design item 5 (music on the main menu) or an ending roll.
- Credit imported songs, skins or announcers the player brings. Their
  credits are theirs, shown where song select shows a song's credit
  today.

## 8. Stages

| Stage | What | Tests | Size |
|---|---|---|---|
| 0 | Fix section 2. Serve the OFL text beside `fonts/` and show it from the fonts' entries; recut nothing now, but note `--name-IDs="*"` for the next cut. Each chart part links its licence too. A source line for the MPL crates. The hand's record (its commit field, a link per licence). Desktop's decoder text and flags. Dosis read from `assets/title/PROVENANCE.toml`. A `PROVENANCE.toml` for `assets/announcer-filters/`. Song records refuse unknown top-level keys. The Rust paragraph's wording. `docs/PLAN.md`'s two sentences about REUSE.toml and song select's footer. | xtask unit tests; `generated_credits_parse`; CI's freshness check (`CREDITS.md` changes); the `qps-ploc` walk unchanged | small |
| 1 | The data and the generator, no visible change. `kind` on `THIRD_PARTY.toml` entries; the tier table; `credits/people.toml` with the empty list of 4.5; `also`, `credit_as`, `omit`; `platforms`; structured chart credits; tools (if chosen); the checks of 4.4. New JSON fields with serde defaults, so the old screen reads the new file. | xtask unit tests for every check (an entry with no tier, an unknown key, an `also` that matches nothing, an unknown role); the JSON parses in `ddi_ui`'s test; `CREDITS.md` unchanged | small to medium |
| 2 | Shape 2's index and item pages, in words. The messages in English and Japanese. Privacy and Terms as the last group's pages. | the `qps-ploc` walk in `crates/ui/src/screens/l10n_tests.rs` joins the index, an item page of each kind and the libraries' page; the screens' harness (keys, a pad, taps, Back to the row); desktop offscreen pictures of the index and a song's page at 1280×720 and upright; the web by the verify skill at `#/credits`, read from `__DDI_DEBUG.ui.theme` | medium |
| 3 (a choice) | Pictures: banners on songs' rows and pages, stills on noteskins' where the stills service runs; "Go to the song" if chosen. | offscreen pictures; the stills' ownership tests (a still given up when the page goes) | small to medium |
| 4 | The libraries' page: its filter field; each crate's row opening its notice; the notices split into a second file if chosen; desktop's importer item with Open folder on its notices. | the harness on the filter; a web fetch count in the verify skill | small |
| Later, if wanted | A roll over the index; `CREDITS.md` regrouped by tier. | | |

Stage 0 can ship alone, before any decision on the rest.

Stage 0 was built in round CR0 (2026-12-11), with one part waiting. The
songs' records keep the licence's own link in `url` and the
declaration's page in `declared`. `CREDITS.md` shows both. The screen
does not show the declaration's page yet: its Japanese label needs 宣,
which the Japanese faces lack, and recutting them was outside the round.
`THIRD_PARTY.toml`'s `platforms`, which section 8 puts in stage 1, came
early: it keeps the importer's two Noto entries off the web.

## 9. Choices for the maintainer

Each with a recommendation and its reason.

1. **The screen's shape.**
   - Recommended: shape 2, an index of tiers with each item its own
     page.
   - Why: it is "simple first with the detail on opening an item" with
     the page blocks the game already has, and an item can be opened
     from elsewhere later.
2. **The tiers' names on screen.**
   - Recommended: "Made by", "With the work of", "Built with", and "This
     game" for the source, Privacy and Terms; final words with the
     messages.
   - Why: they say what each group is without the genre's or the
     licences' terms.
3. **Where the judgment calls of 4.3 fall.**
   - Recommended:
     - songs' and noteskins' authors in (b), the songs first;
     - font designers in (c);
     - StepMania, Etterna and danoniplus in (c) only;
     - the voice's reader in (b);
     - the hand's references in (c).
   - Why: (b) is for people whose own creative work is in the game, (c)
     for projects and collections.
4. **Who is in tier (a), with which roles (4.5).**
   - Recommended: the maintainer fills `people.toml`; until then (a)
     shows nothing rather than a guess.
   - Why: only he knows who was involved, and the records name nobody
     but him.
5. **Whether coding assistants are named.**
   - Recommended: if named, in (c) among the tools, by what the
     repository records.
   - Why: they are tools that made code, as fonttools made the font
     cuts.
6. **Whether the authors of the Rust libraries are named beyond their
   crates.**
   - Recommended: no; the crate's name, version, licence and source,
     with the notices' copyright lines.
   - Why: 367 crates' author fields are uneven, and the notices already
     carry the holders the licences ask for.
7. **Whether the Credits screen keeps Privacy and Terms.**
   - Recommended: yes, as the last group's two pages.
   - Why: one place in the game for its legal text, readable offline,
     while Settings and the multiplayer home keep opening the site's
     pages.
8. **The order within a tier.**
   - Recommended:
     - (a) as the maintainer orders `people.toml`;
     - (b) by kind (songs, noteskins, voices), each as song select and
       Settings list them;
     - (c) by kind, then by name.
   - Why: the order a player already knows from the rest of the game.
9. **What Basic shows against Advanced.**
   - Recommended: the same items at both; commits, folders, dates, files
     left out, SPDX expressions and configure flags at Advanced only;
     every obligation at both.
   - Why: the credits are not settings, and an obligation must not
     depend on a switch.
10. **Whether a credits roll exists at all.**
    - Recommended: not now; perhaps with item 5's music.
    - Why: it adds presentation, not information, and needs the index
      behind it anyway.
11. **Fixing section 2 first.**
    - Recommended: yes, as stage 0, before the rest.
    - Why: they are the gaps in what the licences ask, and they do not
      wait on the design.
12. **"Go to the song" on a bundled song's page.**
    - Recommended: yes, in stage 3.
    - Why: song select already opens at a song from elsewhere (the play
      history's `MenuPlace::go_to`), and it joins the credit to the
      work.
13. **One credits file, or the notices split off.**
    - Recommended: one file for now.
    - Why: 40.7 KB gzip fetched on opening is small; split only if a
      measure says so.
14. **Which tools are named.**
    - Recommended: those whose output ships, from the records (Kokoro-82M
      and its phonemizers, fonttools, uharfbuzz, ttf-parser,
      rsvg-convert, oxipng, SkinCraft, Blender, SoundCraft), not every
      tool of the build.
    - Why: they made something in the game; the build's tools did not.
15. **`CREDITS.md` regrouped by tier.**
    - Recommended: not until the screen is built; then optional.
    - Why: it is the repository's reference by kind of record, and its
      freshness check works either way.
16. **Pictures at all (stage 3).**
    - Recommended: yes for songs' banners; noteskins' stills where the
      stills service runs; words elsewhere.
    - Why: they are already drawn for song select and Settings, and the
      maintainer has preferred the game's own pictures to words.
