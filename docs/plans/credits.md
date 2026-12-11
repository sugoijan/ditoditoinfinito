# The credits revamp (2026-12-11)

A design for the maintainer to decide. Only its stage 0 is built (round
CR0, 2026-12-11; section 8). It covers item 4 of `docs/PLAN.md`'s "What
comes next (the maintainer, 2026-11-25)".

The maintainer read the first version on 2026-12-11. He accepted its
recommendations in general, and he steered the screen's shape. This
version (round CR2, the same day) records his words and rewrites the
screen to them. It proposes:

- three tiers over today's real entries (section 4);
- which entries a licence obliges and which are credited by courtesy
  (4.6);
- what in the game a model made or helped make, from the repository's
  records (4.7);
- two variants of the first screen and of the way down, with one
  recommended (section 5);
- small stages (section 8);
- the choices still open (section 9).

Section 2 lists what was wrong or missing in the credits before stage 0.
Stage 0 fixed it.

Every statement about today was read in the code at `dev`'s tip of
2026-12-11 (commit `e10e299e1`). Sizes and counts come from the
generated files at that commit (`credits/CREDITS.md`,
`credits/THIRD_PARTY_RUST.md`, and `target/credits/credits.json` and
`credits-desktop.json` as `xtask gen-credits` last wrote them on
2026-12-07; the committed Markdown agrees with them). Round CR2's
additions (4.6, 4.7) were read at `8665a1609`, the stage 0 stack.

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

## The maintainer's steer (2026-12-11)

His words on the first version, in full:

> "Your recommendations seem good. For now it is still a single person
> "creation", but I expect to have other people involved, particularly
> for announcer packs and bundled songs (but I'd still author the
> stepcharts). I do think agents/assistants should be credited as well
> (which also implicitly doubles as a "discolure", since I'm considering
> publishing to Steam it is relevant, but not the mandatory discolure of
> use of AI in generative artwork, which doesn't apply here, and we
> should make it so it doesn't apply here, so the credits should reflect
> that). But the screen's shape is what I want to steer the most. To me
> there's a clear rationale and I want to try to explain it. The credits
> should balance being complete and being useful, the "complete" aspect
> has to cover what every license requires (every license that actually
> applies, and there's a nuance there, license from source code of tools
> used to build the game but where no code makes it in, does not
> necessarily applies), the "useful" aspect is about not being boring or
> rather being easy to "consume" as a player, because nobody is
> interested in a wall of text. The tiers help solve that, but I want
> the UX to be clean and intuitive, avoiding overexplaining what each
> tier is or having a super complete index that can navigate everywhere,
> which would make it less usable simply because it would be complex, so
> navigation between tiers should be easy not because the UI explains
> what to do but because a curious player can easily access more
> in-depth details about the credits rather than having to reach into
> the code or the repository."

What he decided:

- **Section 9's recommendations of the first version are accepted**
  ("Your recommendations seem good"), except the screen's shape, which
  he steers. Section 9 now holds only what is still open.
- **Assistants are credited**, and the credit is also a disclosure.

The coordinator read his words as six rules. **This is a reading; the
maintainer has not confirmed it yet.**

1. **Complete means every licence that actually applies to what ships**:
   code linked into the game, copied code, fonts, songs, skins, voices,
   images. A tool whose code does not end up in the game, and whose
   output carries no obligation, is credited by courtesy: its name,
   what it was used for, a link. No licence text. The generator knows
   the difference (4.6).
2. **Useful means it reads as credits, not as an index or a legal
   page.** The first screen has:
   - no sentence explaining a tier;
   - no table of contents;
   - no search or filter field;
   - no list long enough to be a wall.

   The whole first screen should be visible at 1280×720 without
   scrolling, with little scrolling on a phone held upright.
3. **Depth comes from opening, one level at a time, by one gesture
   used everywhere.** Enter or a tap on a thing opens it. Back goes up
   one level and lands on the thing it came from. A level shows only
   its own level. There is no hub that reaches everywhere, no
   cross-link between tiers, and nothing a person must read to know
   what to press.
4. **Nothing today's page shows is lost; it moves down.** The deepest
   level carries the full legal content: notices, licence texts,
   sources, commits, modifications. The design states how many presses
   reach each kind of licence text from the first screen (5.5).
5. **Those directly involved**: one person today. The structure takes
   more people without a redesign: announcer voices and bundled songs
   made for the game by others, the stepcharts still his.
6. **Assistants are credited plainly and factually**, among what the
   game was built with, as a disclosure too. The design inventories,
   from the records only, every place a model's output ships or helped
   (4.7). It proposes wording that claims nothing false in either
   direction.

## In short

- **Before stage 0**, the Credits screen was one long page opened from
  the start menu.
  - It had 257 top-level blocks and 119 things to press.
  - At 1280×720 it was about 8,750 pixels tall with every fold closed:
    about fifteen screens of its 580-pixel column.
  - On a phone 390 wide it was about 13,700 pixels: about eighteen
    screens.
  - It named people only inside works ("Beatucada — Kurio Prokos") and
    never named who made the game.
- **What was wrong** (section 2), fixed by stage 0:
  - the web shipped the Iosevka fonts without the OFL text;
  - the songs' chart licence links pointed at a guidelines page;
  - the MPL-2.0 libraries did not say where their source is;
  - smaller display and record errors.
- **Obligations** (section 3, 4.6):
  - every licence in use, what its text asks, and where the screen
    meets it;
  - which entries are obliged and which are courtesy;
  - one licence that applies and is credited nowhere today: Rust's
    standard library (4.6).
- **Tiers** (section 4):
  - (a) **Made by**: made for the game. One person today.
  - (b) **With the work of**: work by others that was not made for the
    game.
  - (c) **Built with**: tools, libraries and asset bases, the coding
    assistants among them.
- **What a model made** (4.7):
  - Shipped and model-made: the two announcer voices' sound, which is
    synthesized speech (Kokoro-82M), and parts of the code and the
    text, written with coding assistants.
  - No record names an image, texture, 3D, music or chart model for
    anything the game ships.
  - The game's own pictures and models come from editors (SkinCraft,
    Blender), fonts shaped to outlines, and programs and shaders
    written for the game.
- **The screen** (section 5): two variants. Both meet the reading's
  rules, and both reach every licence text in at most three or four
  presses.
  - **A. "Names on one screen"** (recommended): the three tiers on one
    screen, each a few lines of names. A line opens its list, a list
    opens an item, an item opens its licence. 15 things on the first
    screen; at most 3 presses to any licence text.
  - **B. "Three cards"**: three cards and the game's own row. A card
    opens its tier, then as A. 6 things on the first screen; at most
    4 presses.
- **Stages** (section 8):
  - stage 0 is built;
  - stage 1 is the data and the generator, with no visible change;
  - stage 2 is the chosen variant in words;
  - stage 3 adds pictures.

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

### 4.1 The rule

The first version proposed this rule; the maintainer accepted it. Tier
names are the accepted recommendation of the first version's choice 2;
their final words come with the messages.

- **(a) Made by**: a person who did work for this game: wrote its code
  or art, made its own assets, made its charts, songs or voices for it,
  tested it, reviewed its translations. Their own works in the game are
  listed under their names.
- **(b) With the work of**: a person or group whose own creative work
  is in the game, but who did not make it for the game.
- **(c) Built with**: tools, libraries, code and asset bases: projects
  and collections the game takes from or is made with. They are
  credited by the project's name, with the people inside the detail.
  The coding assistants are here (4.7).

What the maintainer expects next (his words of 2026-12-11) fits the
rule without a change:

- a song or an announcer voice made for the game by someone else puts
  that person in (a), with the work on their page;
- the work's licence page stays under the work;
- the stepcharts stay his, so a song made for the game by another
  musician shows two people in (a), each with their part.

A song not made for the game stays in (b), whoever charted it.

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
| Fonts: Iosevka, Noto Sans CJK JP, Dosis | 11 files, 3 families | (c) | type families used as a base for the UI |
| The video decoder: FFmpeg, zlib, wasi-libc, compiler-rt | 1 + 3 | (c) | libraries |
| Code taken from other projects: StepMania (3), danoniplus (key tables), Etterna's MinaCalc | 5 entries | (c) | code and data, credited with notices |
| Noto Emoji and its flags | 4 entries, 4,012 images | (c) | an asset base |
| The hand's CC0 references (Dan Ulrich's mesh, MZiemys' bones), JangaFX's explosion | parts of 2 entries | (c) | asset bases from collections (Blender's demo files, Blend Swap, JangaFX's free VDBs) |
| Rust crates | 172 web, 367 desktop | (c) | libraries |
| Rust's standard library | not credited today (4.6) | (c) | a library linked into every build |
| The importer's runtime (desktop): Ruffle and its crates, Noto Sans and Noto Sans Math | 2 entries; its own notices in its bundle | (c) | a library bundle, desktop only |
| Kokoro-82M and the phonemizers | the announcers' "made with" | (c), courtesy | tools whose output ships |
| Other tools whose output ships (1.3's list) | not shown today | (c), courtesy | tools |
| Coding assistants | not shown today | (c), courtesy and disclosure | 4.7 |
| Twitch's Glitch | 1 | (c), as a mark | a trademark, not a work credited by licence |
| OutFox Serenity, as the collection the songs come from | named in each song's source | (c) | an asset base; its contributors also appear as holders |

### 4.3 Judgment calls

The maintainer accepted the first version's recommendations for these
on 2026-12-11. They stand as follows:

1. The bundled songs' authors are in (b), shown first in it.
2. Noteskin authors whose skins the game changed are in (b) for the
   original work. The changes are in (a), under the maintainer's works.
3. Font designers are in (c), the designer named on the item.
4. StepMania, Etterna and danoniplus are in (c) only. The game's format
   support is not a credit.
5. The reader the Japanese voice learned from is in (b).
6. The hand's CC0 references are in (c), the artists named on the item.
7. Coding assistants are credited (his words of 2026-12-11), in (c)
   among the tools. Their wording and placement are open (section 9).

### 4.4 What the sources do not carry, and where it would live

| Missing | Today | Proposed home |
|---|---|---|
| An entry's tier | nowhere | derived from its kind in the generator (a table in `xtask/src/credits.rs`); an entry of `THIRD_PARTY.toml` gains a required `kind` (`code`, `data`, `art`, `font`, `model`, `mark`, `library`), since its entries are mixed |
| Whether an entry is obliged or a courtesy | nowhere | derived from its kind and licence (4.6); a `courtesy = true` entry carries no licence text |
| Who is in (a), and their roles | nowhere; only the maintainer appears, as a holder | `credits/people.toml`, hand-written: each person an `id`, a shown `name`, `roles` from a fixed list, `works` (ids of the records they made for the game), an optional `link`, an optional `order` |
| One person, several spellings | holder strings and `#CREDIT` tags as written ("2018 tickle" and "tickle"; "Adobe" and "2014-2021 Adobe (…)") | `people.toml`'s `also = [...]`: the strings that mean them. The credits still show the source's own words on the item, as the licences ask ("in any reasonable manner requested by the Licensor"). The first screen uses the shown `name` |
| A person's link | only the work's source repository | `people.toml`'s `link`, only where the person gives one |
| Credit as, or not at all (CC BY 4.0 §3(a)(3)) | nowhere | `people.toml`'s `credit_as`, and `omit = true` for a licensor's request; the generator then leaves the name off every entry |
| Which build an entry is in | `platforms` on `THIRD_PARTY.toml` entries (built early, stage 0) | the same field on every kind of entry |
| Structured chart credits | preformatted strings ("dance-single Challenge 11") | the chart's layout, difficulty and meter as fields, worded by the screen in the UI's language |
| Tools whose output ships, and the coding assistants | in free-text modification strings; assistants nowhere | `credits/tools.toml`: each a name, what it made in the game, a link, `courtesy = true`, and for an assistant `assistant = true` |
| Whether a work was made with a model | `made_with` on the announcers; nowhere else | a `made_with` on any record whose content a model produced, read by 4.7's check |
| A picture for an item | songs: `banner` in `PROVENANCE.toml`; skins: none, but the game draws stills of any skin | no new data |

The generator's checks:

- every entry resolves to a tier;
- every `THIRD_PARTY.toml` entry has a known `kind`;
- an obliged entry carries what its licence asks (a notice, a licence
  link, a source where MPL or LGPL asks one);
- a courtesy entry carries no licence text;
- unknown keys are refused everywhere (song `PROVENANCE.toml`'s top
  level since stage 0);
- every `also` string in `people.toml` is found in some record, so the
  file cannot go stale;
- every tier (a) person has at least one role from the list;
- every id in `works` names a record;
- `platforms` holds only `web` and `desktop`.

What stays generated: everything else, as today, from the same records.
`people.toml` and `tools.toml` hold no third party's credit text.

### 4.5 Tier (a)

Today the repository's records name one person as the maker. That
person is the copyright holder of the game's code and own assets, as
`REUSE.toml`'s default annotation writes it: **すごいジャン**. The same
name is the holder of Infinito, the six skins' changes and the two
voices, the `author` of the announcer packs, and in
`assets/hand/NOTICE.txt`. **For the maintainer to confirm**: the name as
shown, and whether a link goes with it.

```toml
# credits/people.toml — tier (a), "Made by". The maintainer confirms
# the name and fills the roles; more people join as their work does.

[[person]]
id = "sugoijan"
name = "すごいジャン"   # as REUSE.toml writes the holder: TO CONFIRM
roles = []             # TO FILL, from the list below
# link = ""            # optional
```

The roles the repository's own records suggest, as a starting list:

- **development** (the code: `REUSE.toml`'s holder);
- **design and art** (the theme, the title, the icon, Infinito, the
  keycaps and controllers: their records and tools);
- **charts** (none of the bundled charts is his today; he will author
  the stepcharts of songs made for the game);
- **announcers** (the two voices: their `author`);
- **the dancing hand** (its rig and calibration: `assets/hand/NOTICE.txt`);
- **testing** (`AGENTS.md`: the maintainer tests by hand in Firefox and
  Safari);
- **translation review** (`locales/*/reviewed.toml`: the 3,141 Japanese
  reviews recorded so far are all `by = "agent"`, none `human`; so the
  role is not his by the records yet).

The kinds of role his words expect from others: **music** (a song made
for the game) and **voice** (an announcer pack made for it).

### 4.6 What a licence obliges, and what is courtesy

Section 3's table holds every licence and what its text asks. By kind
of entry:

| Kind | Obliged or courtesy | What it must carry | Why |
|---|---|---|---|
| The game's own code and assets (MIT) | obliged | the copyright line and the MIT text | the licence asks the notice in copies |
| Rust crates linked into a build | obliged | name, version, licence, notice; MPL crates their source | 3's table |
| Rust's standard library (`std`, `core`, `alloc` and what they bring in) | obliged; **credited nowhere today** | its licence (MIT OR Apache-2.0) and notice | it is compiled into every binary and the wasm. `cargo tree` does not list it, so the generator never saw it. Its exact contents per target were not checked here (no build in this round) |
| The video decoder and its components | obliged | LGPL text, source, relinking, components' notices | 3's table |
| The importer's runtime (desktop) | obliged | its bundle's own notices | `docs/plans/danoni-importer.md` |
| Copied code and data (`THIRD_PARTY.toml`) | obliged | notices as each licence asks | 3's table |
| Fonts | obliged | copyright and the OFL text | OFL condition 2 |
| Songs, noteskins, emoji, flags | obliged (CC BY, BY-SA, Apache); courtesy where CC0, Unlicense or public domain | as 3's table | 3's table |
| The announcer voices (ours, CC0) | courtesy for the license; their `[[trained_on]]` credit kept as the record writes it | the reader and the corpus's licence | the record credits CC BY 3.0 readings the voice learned from; whether that is an obligation is not decided here, and the credit stays |
| Twitch's mark | obliged by its owner's guidelines, not a licence | the trademark line, verbatim | 3's table |
| Tools whose code does not ship (Kokoro-82M, its phonemizers, Blender, SkinCraft, fonttools, uharfbuzz, ttf-parser, rsvg-convert, oxipng, SoundCraft, ffmpeg's encoder for the voices' MP3s) | courtesy | name, what it made, a link; no licence text | their licences cover their own code, which the game does not include. The first version's accepted choice 14 names only those whose output ships |
| The build's own tools (the compiler, Trunk, wasm-opt, swc) | not named | — | accepted choice 14 |
| Coding assistants | courtesy, and a disclosure | name, what they helped with (4.7) | no licence reaches the game through them |

### 4.7 What a model made or helped make

Read from the repository's records alone: provenance files, tools'
folders and READMEs, the history. No store's policy was looked up. This
section states facts; it decides nothing.

**Shipped, and made by a model:**

- **The announcer voices' sound** (`assets/announcers/Clank/en/` and
  `ja/`).
  - Both are synthesized speech, made with Kokoro-82M: `made_with =
    "Kokoro-82M (hexgrad, Apache-2.0)"`, voices `bm_george` and
    `jm_kumo`, by `tools/announcer-design/kokoro.py pack` from
    `pack.toml` and `pack-ja.toml`.
  - `docs/plans/announcers.md` records Kokoro "as the placeholder".
    It also records that Kokoro's model card says some of its training
    audio was closed services' synthetic speech.
  - The Japanese voice's record credits CC BY 3.0 readings it learned
    from (`[[trained_on]]`).
  - **This is the one shipped content a player hears that a model
    made.**
  - The ElevenLabs auditions (`tools/announcer-design/announcer.py`)
    are never committed or bundled (`AGENTS.md`).
  - The lines' texts are in `pack.toml` and `pack-ja.toml`. Every
    commit to them on `dev` is the maintainer's; the records do not
    say who drafted them.
- **Code and text written with coding assistants.**
  - `AGENTS.md` is "Orientation for coding agents (and humans)". It
    sets rules for agents' commits, runs and translations.
    `.claude/skills/verify/` is the agents' recipe for checking the
    web build.
  - Across all branches, 253 commits without merges have the author
    "Codex", from 2026-10-08. Most touch `tools/danoni-dump` (the URL
    importer's SDK, which the desktop's importer bundle ships) and
    `docs/research`; some touch the game's crates.
  - Commit trailers across all branches name "Codex" (3) and "Claude
    Opus 5.5" (5) as co-authors.
  - Branches named `codex/…` made work that is now in the game:
    - the dancing hand's runtime files (`assets/hand/provenance.json`:
      `"source_branch": "codex/dancing-hand-preview"`);
    - its later work (`docs/plans/dancing-hand.md` names
      `codex/hand-audit-recovery` and `codex/hand-gameplay-update`).
  - On this branch's own history (`8665a1609`), all 2,016 commits
    without merges name the maintainer as author. The history does not record, commit by
    commit or line by line, what an assistant wrote.
- **The Japanese text.**
  - `locales/ja/reviewed.toml` records 3,141 reviews, all `by =
    "agent"`, none `by = "human"`.
  - `locales/README.md` says a translation an agent writes is a draft
    until reviewed, and that `human` is the maintainer's mark.
  - So the records show agents reviewed all of it. They do not record
    per message who drafted it.

**Shipped, and made without a generative model, by the records:**

| What ships | What made it (the record) |
|---|---|
| The icon (`assets/icon/`) | a vector arrow (`arrow.svg`) over a "frozen 512 px holographic color field" (`color.png`) taken once from the game's own WGSL material; composed by `crates/icon` (`assets/icon/README.md`) |
| The title and wordmark (`assets/title/dosis.png`) | Dosis shaped to outlines with fonttools and uharfbuzz by `tools/title-design/generate.py`, rasterized by `rasterize.cjs` (`assets/title/PROVENANCE.toml`) |
| The keycaps (`assets/ui/keycaps*.svg`, `keycaps.png`) | Blender scenes made by `tools/keycap-design/generate.py` (`bpy`) and vector scripts beside it ("Original OEM-inspired UI artwork", its README) |
| The controller art (`controllers.png`, `controller.svg`) | Blender 5.2.2 through `tools/controller-design/generate.py` and Pillow; the home's body drawn by `body.py` ("Generated by tools/controller-design/body.py", in the file) |
| The menu rain (`menu-rain.svg`) | Infinito's outer contours at eight line weights (the file's own comment) |
| The play HUD's atlas (`play-hud.r8`) | `tools/play-hud-design/generate.py` from the bundled fonts and the title (Pillow, SciPy) |
| Other UI images (cursors, icons, volume, the cloud) | SVG drawings; `cloud-upload.svg` states its circles and path in a comment |
| Infinito, the noteskin | "Original SVG artwork, WGSL materials, Lua and metrics authored with SkinCraft and an experimental playground" (its `PROVENANCE.toml`) |
| Peters-DDR's center and derived parts | constructed in SkinCraft/PhotoCraft from the original pixels (`tools/noteskin-peters/design/`) |
| Delta's center | `tools/noteskin-centers/generate.py`, from the skin's own art |
| The dancing hand (`hand.glb`, `model.json`) | derived from Dan Ulrich's CC0 Blender mesh; "modeling, rigging, skin weights and corrective morphs, the calibration … and the code are by すごいジャン" (`assets/hand/NOTICE.txt`); copied from the `codex/dancing-hand-preview` branch |
| Generated backgrounds | the game's own shaders over the music's analysis. "Generated" in the game's sense means drawn by code, not by a model |
| The Stadium filter responses (`assets/announcer-filters/`) | captured from SoundCraft 0.20.1 (its `PROVENANCE.toml`, stage 0) |
| The bundled songs, their charts and pictures; noteskins by others; Noto's emoji and fonts | third-party works. Their records give holders and licences and say nothing of how they were made |

What the records leave open, for the maintainer's question:

- Several of the pictures above are drawn by programs: Blender scripts,
  Python generators and the game's shaders.
- The history does not say whether a coding assistant wrote parts of
  those programs. Some were made on branches or in rounds where
  assistants worked.
- No record names an image, texture, 3D, music or chart generation
  model anywhere.

**Wording proposed for the credit** (English; a sketch, its final words
and its Japanese with the messages). It claims only what the records
show:

> **Coding assistants** — Claude · Codex
> Parts of the game's code and text were written with these coding
> assistants, and its Japanese text was reviewed with them.

> **Speech synthesis** — Kokoro-82M
> The announcers' voices are synthesized speech made with this model.

And, if the maintainer wants the negative statement, only about the
game's own work:

> The game's own pictures and 3D models were made in editors, from
> fonts, or by programs written for the game, not by an
> image-generating model.

These lines say nothing about the third-party works, whose records do
not say how they were made. They do not deny that assistants helped
write the programs that draw pictures. "Claude" and "Codex" are the
names the records use; whether the credit adds their makers' names is
the maintainer's.

## 5. The screen

### 5.1 What the steer rules out

The first version's three shapes, against the reading's rules:

- **Shape 1, one page folded by tier.**
  - An open fold pushes the rest down.
  - Two open items make a wall again.
  - Ruled out by rules 2 and 3: a level shows its own level only.
- **Shape 2, an index with every item on it** (the first version's
  recommendation).
  - Its first page listed every song, skin and library group:
    about 40 rows, about three screens at 1280×720.
  - That is the "super complete index" his words reject.
  - Ruled out as it was; both variants below keep its item pages.
- **Shape 3, a roll.**
  - A presentation, not a way down.
  - Not now (the first version's choice 10, accepted).

What both variants keep from shape 2: an item's own page, Back landing
on the row it came from, and an item reachable by its id (a song's, for
item 5 later).

### 5.2 What both variants share

**Levels.**

- **The first screen** holds the three tiers and the game's own row:
  source and licence, privacy, terms.
- **A list** holds the items of one kind: the songs, the noteskins, the
  fonts, the Rust libraries, the tools.
- **An item's page** holds the item: who, what, its licence by name,
  source, what was changed. The page holds what today's page held for
  that entry; Advanced adds the technical lines.
- **A licence text or notice** is the deepest level. A licence the
  records give by its address (the Creative Commons licences, Apache)
  opens that address, as the licences ask a link. A notice the records
  carry (MIT with its holders, StepMania, the OFL, a crate's) shows in
  the game.

**One gesture.**

- Enter, Space, a pad's South or a tap opens the thing under it.
- Back (Escape, Backspace, a pad's East, the header's Back) goes up one
  level, focused on the thing it came from.
- Arrows (and W A S D, the number pad) move by place, as on Settings'
  cards.
- No shoulders, no More, and no keys of the credits' own: nothing to
  learn.
- A link (an address) opens outside the game, as today: on the web in a
  new tab from the press, on desktop in the system browser.
- "Go to the song" (accepted choice 12) is a button on a bundled song's
  page. It leaves the credits for song select and is no link between
  tiers.

**Words.**

- No sentence explains a tier. A tier is its heading alone.
- Each row's own words are its names. A small quiet word says what kind
  of thing it is ("songs", "fonts").
- Names, titles, licences' names, notices and the records' strings are
  data (`UiText::data`).
- Headings, kind words and labels are messages in `pages.ftl`, in
  English and Japanese.

**Basic and Advanced** (accepted choice 9).

- The same levels, rows and items at both levels; every obligation at
  both.
- Advanced adds the technical lines to an item's page: commits, folders,
  dates retrieved, files left out, SPDX expressions, the decoder's
  configure flags, `THIRD_PARTY.toml`'s file lists.
- The first screen and the lists do not differ.

**Privacy and Terms** (accepted choice 7).

- On the first screen, in the game's own row with the source and
  licence, at the bottom.
- Each opens its page: the same text as the site's, in the UI's
  language.

**Reduced motion.**

- Levels come in as every page does, settling at once under reduced
  motion.
- Nothing on the first screen moves.

**Pictures** (accepted choice 16; stage 3).

- None on the first screen, which stays names.
- A song's banner on its row in the songs' list and on its page.
- A noteskin's still on its row and page, where the stills service runs
  (not on a phone's browser outside Settings, `chooser_stills::small`).

**Long lists.**

- The Rust libraries' list is the one long list: 172 crates on the web,
  367 on desktop, and Rust's standard library first.
- It is two levels down. No filter field at first; a filter is a later
  option if the list proves hard to use (section 9).

**Courtesy entries** (4.6).

- They show a name, what it made and a link, and open no licence
  level.

### 5.3 Variant A: names on one screen (recommended)

The first screen is the three tiers, each with a few rows. A row is a
line of names with a quiet word for its kind. A row opens its list, or
its item where the kind has one item.

At 1280×720 the tiers sit in two columns (the page's `Columns` block):
(a) and (b) on the left, (c) on the right, the game's row under both.

```
≡  DITO DITO INFINITO | CREDITS                         (sketch, not the look)

  MADE BY                                  BUILT WITH
    すごいジャン                          ›    Iosevka · Noto Sans CJK JP · Dosis   ›
                                                fonts
  WITH THE WORK OF                             FFmpeg                               ›
    Kurio Prokos · Lagoona · Sevish ·     ›      video
    Jack5 · Timo Kitsune · and 14 more         StepMania · danoniplus · Etterna     ›
      songs                                      code
    Peter Lawrence · shakesoda ·          ›    Noto Emoji                           ›
    hanubeki · Aozora Tori · tickle              emoji
      noteskins                                Rust and 172 libraries               ›
    TV Nishinippon                        ›      libraries
      a voice's readings                       Kokoro-82M · Blender · SkinCraft …   ›
                                                 tools
                                               Claude · Codex                       ›
                                                 coding assistants
                                               Twitch                               ›
                                                 a trademark

  Dito Dito Infinito · MIT                  Privacy                 Terms of use
```

- **Things on the first screen**: 15. That is 1 in (a), 3 in (b), 8 in
  (c), and 3 in the game's row. Desktop adds a 16th, the song
  importer's runtime ("Ruffle · Noto Sans").
- **Height**, estimated with the page's sizes (a heading about 34 px, a
  row of a line and its kind word about 46 px):
  - left column about 250 px, right about 400 px;
  - with the game's row, about 460 px of the 580 between header and
    footer;
  - no scrolling.

On a phone held upright (390×844), one column:

```
≡ CREDITS                     (sketch)

 MADE BY
   すごいジャン              ›
 WITH THE WORK OF
   Kurio Prokos · Lagoona ·  ›
   Sevish · and 16 more
     songs
   Peter Lawrence ·          ›
   shakesoda · and 3 more
     noteskins
   TV Nishinippon            ›
     a voice's readings
 BUILT WITH
   Iosevka · Noto · Dosis    ›
     fonts
   FFmpeg  video             ›
   StepMania · danoniplus ·  ›
   Etterna  code
   Noto Emoji  emoji         ›
   Rust and 172 libraries    ›
   Kokoro-82M · Blender …    ›
     tools
   Claude · Codex            ›
     coding assistants
   Twitch  a trademark       ›

 Dito Dito Infinito · MIT
 Privacy     Terms of use
```

- About 760 px of about 700 visible: a little scrolling, about a tenth
  of the screen. Rows whose names fit put the kind word on the same
  line.

The way down from a row:

| Row | Level 1 | Level 2 | Level 3 |
|---|---|---|---|
| すごいジャン | the person's page: roles, works made for the game (Infinito, the voices, the skins' changes, the hand), each with its licence | a work's licence (MIT notice; CC0) | — |
| songs | the four songs, each with its banner and people | a song's page: music, charts, graphics, each who and its licence; the chart authors by chart; source; changes | the licence's address, and the page where the part's licence is declared |
| noteskins | the nine skins, each with its still and author | a skin's page: its parts, who, licence, changes | its `LICENSE` text or the licence's address |
| a voice's readings | the item: the reader, the corpus, CC BY 3.0, which voice learned from it | the licence's address | — |
| fonts | the three families, each its files and copyright lines, and the OFL | the OFL text | — |
| video | FFmpeg's page for this shell: its components, source, relinking | each licence text (LGPL, zlib, …) | — |
| code | the projects' entries (StepMania's three, danoniplus, Etterna, the Noto glyph, the hand's assets) | an entry's page | its notice |
| emoji | Noto Emoji and its flags (four entries) | an entry's page | its licence or notice |
| libraries | Rust's standard library, then the crates | a crate's page: version, licence, source | its notice |
| tools | each tool: name, what it made in the game, link (courtesy) | the tool's link | — |
| coding assistants | the item: the disclosure's words (4.7), the names (courtesy) | — | — |
| Twitch | its page: the trademark line, verbatim | — | — |
| Dito Dito Infinito · MIT | the game's source, its MIT notice and holder | — | — |
| Privacy, Terms of use | the text | — | — |

### 5.4 Variant B: three cards

The first screen is three cards and the game's row. Each card is a
tier: its heading and a few names in the order of its contents, the
most a card fits, then "and N more". A card opens its tier's page.
That page is Variant A's rows for that tier, and the way down from
there is Variant A's.

At 1280×720, the three cards side by side:

```
≡  DITO DITO INFINITO | CREDITS                         (sketch, not the look)

  ┌──────────────────┐   ┌──────────────────────┐   ┌──────────────────────┐
  │ MADE BY          │   │ WITH THE WORK OF     │   │ BUILT WITH           │
  │                  │   │                      │   │                      │
  │ すごいジャン      │   │ Kurio Prokos         │   │ Iosevka · Noto · Dosis│
  │                  │   │ Lagoona              │   │ FFmpeg               │
  │                  │   │ Sevish               │   │ StepMania · Etterna  │
  │                  │   │ Jack5                │   │ Rust and 172 libraries│
  │                  │   │ Peter Lawrence       │   │ Claude · Codex       │
  │                  │   │ and 20 more          │   │ and 3 more           │
  └──────────────────┘   └──────────────────────┘   └──────────────────────┘

  Dito Dito Infinito · MIT                  Privacy                 Terms of use
```

On a phone held upright, the cards stacked, each shorter:

```
≡ CREDITS                     (sketch)

 ┌──────────────────────────┐
 │ MADE BY                  │
 │ すごいジャン              │
 └──────────────────────────┘
 ┌──────────────────────────┐
 │ WITH THE WORK OF         │
 │ Kurio Prokos · Lagoona · │
 │ Sevish · and 22 more     │
 └──────────────────────────┘
 ┌──────────────────────────┐
 │ BUILT WITH               │
 │ Iosevka · FFmpeg ·       │
 │ Claude · Codex ·         │
 │ and 5 more               │
 └──────────────────────────┘

 Dito Dito Infinito · MIT
 Privacy     Terms of use
```

- **Things on the first screen**: 6 (three cards, three in the game's
  row), on both shells.
- **Height**: about 350 px at 1280×720, and about 510 of about 700 on a
  phone. No scrolling on either.
- **A tier's page**: (a) the people; (b) songs, noteskins, a voice's
  readings; (c) Variant A's eight or nine rows. Each page fits a screen
  at 1280×720.
- **Made by with one person**: the card could open the person's page
  at once while (a) has one person. That would break "one gesture,
  one level", so the proposal keeps the list of one.

### 5.5 Presses to a licence text

From the first screen's focus, counting presses that open, not arrow
moves:

| Kind | Variant A | Variant B |
|---|---|---|
| The game's own MIT notice | 1 | 1 |
| Privacy, Terms of use | 1 | 1 |
| Twitch's trademark line | 1 | 2 |
| The maker's works' licences | 2 | 3 |
| Fonts: the OFL text | 2 | 3 |
| The video decoder's licences | 2 | 3 |
| A voice's readings: CC BY 3.0 | 2 | 3 |
| A song's part's licence | 3 | 4 |
| A noteskin's licence or `LICENSE` text | 3 | 4 |
| Copied code's notice | 3 | 4 |
| An emoji entry's licence | 3 | 4 |
| A Rust crate's notice | 3 | 4 |
| Tools and assistants | none: courtesy | none: courtesy |

Every licence text today's page shows has a place on this table.
Nothing is lost; each moved down.

### 5.6 Recommendation

**Variant A.**

- It reads as credits from the first look: names, most of the game's
  people visible without a press.
- All three tiers sit on one screen, so moving between them is moving
  the focus. That is "navigation between tiers should be easy" with
  nothing to learn.
- It is one press shallower everywhere.

Variant B's first screen is cleaner, with six things, and no scrolling
on a phone. It costs a press on every path, and a tier's names are cut
to a handful before the player opens it.

If the maintainer finds 15 rows too many, B is the step down. A
middle way, A with (c) folded into one "Built with" row, is B for one
tier only, and was not drawn.

### 5.7 What it costs on the web

- **The wasm**: a few dozen new messages in two languages and the pages
  of the levels; no new crate, no new widget (`Entry`, `Columns`,
  headings and buttons exist).
- **The fetch**: as today, `credits/credits.json` when Credits opens
  (40.7 KB gzip, 256 KB raw), never at boot.
  - The new fields add an estimated few kilobytes.
  - Splitting off the Rust notices (139 KB raw, 24 KB gzip for the
    whole Rust part) stays a later option: one file for now, the
    accepted choice 13.
- **Pictures**: the four banners song select already caches; one still
  per skin on its list, under the stills service's budget, desktop and
  wide screens.
- **Desktop**: reads `credits-desktop.json` (432 KB) from disk on
  opening, as today.

## 6. What stays as it is

- `credits/CREDITS.md` and `credits/THIRD_PARTY_RUST.md`: generated,
  committed, checked fresh in CI (`gen-credits --check`), by kind of
  record as today (accepted choice 15).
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
- Decide whether any store's disclosure applies, or read any store's
  policy. 4.7 states the records.
- Fetch avatars or pictures of people, or anything from the network.
- Change any licence, record or third-party credit text.
- Translate names, titles, licences, notices or the records'
  modification strings.
- Design item 5 (music on the main menu) or a roll.
- Credit imported songs, skins or announcers the player brings. Their
  credits are theirs, shown where song select shows a song's credit
  today.

## 8. Stages

| Stage | What | Tests | Size |
|---|---|---|---|
| 0 (built) | Fix section 2. Serve the OFL text beside `fonts/` and show it from the fonts' entries; recut nothing now, but note `--name-IDs="*"` for the next cut. Each chart part links its licence too. A source line for the MPL crates. The hand's record (its commit field, a link per licence). Desktop's decoder text and flags. Dosis read from `assets/title/PROVENANCE.toml`. A `PROVENANCE.toml` for `assets/announcer-filters/`. Song records refuse unknown top-level keys. The Rust paragraph's wording. `docs/PLAN.md`'s two sentences about REUSE.toml and song select's footer. | xtask unit tests; `generated_credits_parse`; CI's freshness check (`CREDITS.md` changes); the `qps-ploc` walk unchanged | small |
| 1 | The data and the generator, no visible change. Rust's standard library credited (its licence and notice, per target as the toolchain ships it). `kind` on `THIRD_PARTY.toml` entries; the tier table; obliged and courtesy (4.6); `credits/people.toml` with 4.5's entry, its name and roles as the maintainer confirms; `works`, `also`, `credit_as`, `omit`; `platforms` on every kind; structured chart credits; `credits/tools.toml` with the tools and the assistants; `made_with` where 4.7 finds it. New JSON fields with serde defaults, so the old screen reads the new file. | xtask unit tests for every check of 4.4 (an entry with no tier, an unknown key, an `also` that matches nothing, an unknown role, a courtesy entry with a licence text, an obliged entry without one); the JSON parses in `ddi_ui`'s test; `CREDITS.md` gains the standard library and the tools | small to medium |
| 2 | The chosen variant's first screen and its levels, in words. The messages in English and Japanese. Privacy and Terms in the game's row. "Go to the song". | the `qps-ploc` walk in `crates/ui/src/screens/l10n_tests.rs` joins the first screen and one page of each level and kind; the screens' harness (keys, a pad, taps; Back to the row it came from at every level; the press counts of 5.5); desktop offscreen pictures of the first screen at 1280×720 and upright, its height checked against the column; the web by the verify skill at `#/credits`, read from `__DDI_DEBUG.ui.theme` | medium |
| 3 | Pictures: banners on the songs' list and pages; stills on the noteskins' where the stills service runs. | offscreen pictures; the stills' ownership tests (a still given up when the page goes) | small to medium |
| Later, if wanted | A filter on the Rust libraries' list; the Rust notices in a file of their own; a roll. | | |

Stage 0 can ship alone, before any decision on the rest.

Stage 0 was built in round CR0 (2026-12-11). The songs' records keep
the licence's own link in `url` and the declaration's page in
`declared`. `CREDITS.md` and the screen show both; the screen's
Japanese label needed 宣, so the Japanese faces were cut again
(`xtask l10n fonts`).
`THIRD_PARTY.toml`'s `platforms`, which section 8 puts in stage 1, came
early: it keeps the importer's two Noto entries off the web.

## 9. Choices for the maintainer

### Accepted on 2026-12-11

"Your recommendations seem good." The maintainer accepted the first
version's recommendations of this section, except the screen's shape,
which he steered (above):

- the tiers' names;
- the judgment calls (4.3);
- the people in (a) are his to name;
- no authors of Rust libraries beyond their crates;
- Credits keeps Privacy and Terms;
- the order within a tier;
- Basic and Advanced the same items, technical lines at Advanced;
- no roll now;
- stage 0 first;
- "Go to the song";
- one credits file;
- tools named only where their output ships;
- `CREDITS.md` kept by kind;
- pictures for songs and noteskins.

He also decided that coding assistants are credited, as a disclosure
too.

### Still open

1. **The first screen's variant.**
   - Recommended: Variant A, names on one screen (5.3).
   - Why: it reads as credits at once, keeps every tier one move away
     on one screen, and is one press shallower than Variant B.
2. **The assistants' credit: its words and its place.**
   - Recommended: 4.7's two lines (coding assistants; speech
     synthesis), each its own row in "Built with" on the first screen,
     the names as the records give them.
   - Why: a disclosure is plainest where it is seen without a press,
     and the words claim only what the records show.
3. **The synthesized announcer voices.**
   - The two bundled voices are the one shipped content a player hears
     that a model made (4.7).
   - Whether that matters for a store's disclosure, and whether the
     voices stay, change or are said differently, is the maintainer's.
   - No recommendation: the coordinator is raising it with him, and the
     design only states the record.
4. **The negative statement about the game's own pictures.**
   - Recommended: include it only as 4.7 words it (the game's own
     pictures and 3D models, made in editors, from fonts or by
     programs written for the game), and only once the maintainer has
     checked it against what he knows of the programs' making.
   - Why: the records support it for the pictures themselves. They do
     not record who wrote each drawing program.
5. **Tier (a): the name as shown, its link, and the roles.**
   - Recommended: "すごいジャン", as `REUSE.toml` writes the holder, with
     the roles he picks from 4.5's list.
   - Why: it is the only name the records give the maker, and the
     roles are his to state.
