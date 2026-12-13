# The credits revamp (2026-12-11)

A design for the maintainer to decide. Its stages 0 to 3 are built
(rounds CR0 and CR1, 2026-12-11 and 12; section 8), and fixed after his
first test (round CR1b, 2026-12-13; section 10). It covers item 4 of `docs/PLAN.md`'s "What
comes next (the maintainer, 2026-11-25)".

The maintainer read the first version on 2026-12-11. He accepted its
recommendations in general, and he steered the screen's shape. Round
CR2 (the same day) rewrote the screen to his steer as two variants. He
read them on 2026-12-12 and chose another shape: the credits as a
roll. This version (round CR3, 2026-12-12) records his words and
rewrites the screen to them. It proposes:

- three tiers over today's real entries (section 4);
- which entries a licence obliges and which are credited by courtesy
  (4.6);
- what in the game a model made or helped make, from the repository's
  records (4.7);
- the roll: what it lists, how it moves and stops, its input, its
  detail view, what it needs in the code, and the licences checked
  against it (section 5);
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
Round CR3's (section 5's roll) were read at `209a16891`, with the web's
`credits.json` as written on 2026-12-08.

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

## The maintainer's choice (2026-12-12)

His words on round CR2's two variants, the part about the credits, in
full:

> "Also, the credits don't look much different, I'm not sure I notice
> what Stage 0 did. Anyway, I don't want to give a role to myself,
> since there isn't any sort of group organization, I think it makes
> little sense. Just being named in the "MADE BY" section is enough, if
> include a link it should be to `https://sugoijan.dev/`. I do think it
> would look good if we present it as a rolling list, maybe that can be
> scrolled manually. And with a "Thank you for playing!" message at the
> end, even if it's not a game with a story and ending. I think it
> would look good if the header and footer were "hidden" and appeared
> when touching or moving the cursor, but after no activity went into
> hiding again, a scrollbar could be addeed and behave the same and
> maybe pause the scrolling but resume using the same logic as when
> hiding the footer/header, and also use the arrow rain background on
> the credits as well. But still the entries should be interactive and
> opening each entry leads into a view that doesn't scroll, I'm not
> sure what's best maybe some sort of pop up that keeps the main
> credits screen paused in the back and shows the details on top. Does
> that make sense?"

And later the same day, after the coordinator told him the leanings
this design would take:

> "It's OK if the roll is short and we don't use a lot of room. About
> the list of libraries, we shouldn't put all the licenses on the same
> page, we can make one more level of navigation inside the pop-up,
> even though I'm not sure what the best design is, the pop-up was a
> suggestion, but I do want the roll. Other than that your leanings
> seem good."

What it decides is listed in section 9 ("Decided on 2026-12-12"): no
role for him, the link, the roll, its thank-you line and its stop
there, the hidden bars and scrollbar, the rain, details that do not
roll and open one level further, reduced motion, and nothing a licence
asks weakened. The detail view's form is left to the design (5.5).

How the steer's six rules read now:

- Rule 1 (complete), rule 4 (nothing lost, it moves down), rule 5 (the
  structure takes more people) and rule 6 (assistants) stand.
- Rule 2 changes: the first screen is a roll about three screens long,
  not one screen without scrolling. What made rule 2 (no wall to read)
  is met by its moving and its brevity (5.1).
- Rule 3 stands, inside the detail view: one gesture opens, Back goes
  up one level, at every depth.

"A view that doesn't scroll" is read, with the coordinator's leaning
he accepted, as a view that does not roll: a licence text or a list of
libraries is longer than a screen and is scrolled by hand.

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
  - (a) **Made by**: made for the game. One person today, named alone,
    with no role (his choice, 2026-12-12).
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
- **The screen** (section 5): a roll, his choice of 2026-12-12. Round
  CR2's two variants are kept, short, as considered and superseded.
  - It rolls by itself over the start menu's outline rain, from the
    game's title through the three tiers to "Thank you for playing!",
    where it stops with the bars shown.
  - People by name in full; many things (fonts, libraries, tools) one
    line each. About 3 screens at 1280×720, about 47 s at the proposed
    40 pixels a second; 28 entries.
  - The header, the footer and a scrollbar are hidden while it rolls.
    Any key, button, mouse move, wheel or touch stops it and shows
    them; after 3 s without activity they go and it rolls on from
    where it is. The play's quit button's rule, reused.
  - Under reduced motion it never moves by itself and the bars stay.
  - An entry opens its detail view over the paused roll: a large pop-up
    that scrolls by hand, a row of its list opening its thing one level
    further inside it, Back going up a level, then closing, then
    leaving. Never two licence texts on one level.
  - At most 3 presses from a line of the roll to any licence text; the
    licences of the songs, noteskins and the voice's readings named in
    the roll itself.
  - In the code: a screen of its own, the rain shared with the start
    menu, two small reads and one decision in the UI core for the bars.
- **Stages** (section 8):
  - stage 0 is built;
  - stage 1 is the data and the generator, with no visible change;
  - stage 2 is the roll with the bars, the rain and the detail view's
    levels;
  - stage 3 is the detail view's own content;
  - stage 4 adds pictures.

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
  listed in their detail view (5.5), not in the roll.
- **(b) With the work of**: a person or group whose own creative work
  is in the game, but who did not make it for the game.
- **(c) Built with**: tools, libraries, code and asset bases: projects
  and collections the game takes from or is made with. They are
  credited by the project's name, with the people inside the detail.
  The coding assistants are here (4.7).

What the maintainer expects next (his words of 2026-12-11) fits the
rule without a change:

- a song or an announcer voice made for the game by someone else puts
  that person in (a), with the work in their detail view;
- the work's licence stays in the work's own detail view;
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
   original work. The changes were first listed in (a), under the maintainer's works.
   On 2026-12-13 he took them out: the skins "still look identical to
   the originals", the changes "were mostly to fit into the game", and he
   does not want them to imply they are his original work. Only Infinito
   is his among the skins; a changed skin's own entry lists what was
   changed and under which licence.
   The same day he took the built-in announcer's two voices out of his
   works too: they are "basically text through a TTS", the text is not
   final, and voice-acted recordings are to replace them. The roll still
   names the speech model and the readings one voice learned from.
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
| Who is in (a) | nowhere; only the maintainer appears, as a holder | `credits/people.toml`, hand-written: each person an `id`, a shown `name`, an optional `link`, `works` (ids of the records they made for the game), an optional `order`, and optional `roles` from a fixed list for people who join later (none for the maintainer: his choice of 2026-12-12, 4.5) |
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
- a role, where one is given, is from the list;
- every id in `works` names a record;
- `platforms` holds only `web` and `desktop`.

What stays generated: everything else, as today, from the same records.
`people.toml` and `tools.toml` hold no third party's credit text.

### 4.5 Tier (a)

His decision (2026-12-12): his name alone under "Made by", with no
role, "since there isn't any sort of group organization"; and if a
link is shown, `https://sugoijan.dev/`. Round CR2's list of roles
goes.

Today the repository's records name one person as the maker. That
person is the copyright holder of the game's code and own assets, as
`REUSE.toml`'s default annotation writes it: **すごいジャン**. The same
name is the holder of Infinito, the six skins' changes and the two
voices, the `author` of the announcer packs, and in
`assets/hand/NOTICE.txt`. **For the maintainer to confirm**: the name as
shown (section 9, choice 7).

```toml
# credits/people.toml — tier (a), "Made by". More people join as their
# work does.

[[person]]
id = "sugoijan"
name = "すごいジャン"            # as REUSE.toml writes the holder: TO CONFIRM
link = "https://sugoijan.dev/"   # his choice of 2026-12-12
works = [...]                    # the records he made for the game
```

- **Roles** stay possible in the file, optional, for people who join
  later where their part is worth naming: music (a song made for the
  game), voice (an announcer pack made for it), charts, art, code,
  translation, testing. Never one for him.
- **His works** made for the game (Infinito, the two voices, the six
  skins' changes, the hand's rig, the game itself) are listed in his
  detail view (5.5), not in the roll.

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

## 5. The screen: a roll

The maintainer chose the shape on 2026-12-12 (his words above). Every
part of this section that says "proposal" is the design's, for him to
accept or change; the rest is his choice or a fact read in the code.

### 5.1 The shapes considered, and superseded

- **Shape 1, one page folded by tier** (the first version): an open
  fold pushes the rest down. Ruled out in round CR2.
- **Shape 2, an index with every item on it** (the first version's
  recommendation): the "super complete index" his words of 2026-12-11
  rejected.
- **Shape 3, a roll** (the first version): "not now", its choice 10,
  accepted on 2026-12-11. **Now his choice** (2026-12-12): this section.
- **Variant A, names on one screen** (round CR2's recommendation): the
  three tiers on one screen, a line of names a row, "and 14 more" where
  a row would not fit; 15 things; at most three presses to a licence
  text.
- **Variant B, three cards** (round CR2): a card a tier; 6 things; at
  most four presses.

What the roll keeps from them:

- shape 2's page of an item, now the detail view (5.5);
- the variants' rows of names with a quiet word for their kind, now
  lines of the roll;
- one gesture to open and one to go back (the steer's rule 3).

What it drops: the steer's rule 2 as round CR2 read it ("the whole
first screen visible at 1280×720 without scrolling"). The roll is about
three screens long. It is not read as a wall: it moves by itself and
stops when touched, which is his answer to "nobody is interested in a
wall of text". He also said it may be short ("It's OK if the roll is
short and we don't use a lot of room"), so nothing is added to fill
it.

### 5.2 What the roll lists (proposal)

In reading order. Headings only: no sentence explains a tier.

What was chosen, and why it stays short:

- **People by name, in full**: every person of tiers (a) and (b), as
  his accepted leaning says ("names of people in full where there is
  room"). They are 25 or so names, and listing them costs the roll
  about half a minute, so there is room: a roll needs no "and 14 more"
  for people.
- **Things that are many, one line each, a group**: fonts, video,
  code, emoji, libraries, tools. A group names a few of its things and
  its count where the rest would take more than a line (the tools,
  the libraries).
- **Nothing else**: no descriptions, no licence texts, no files, no
  commits. They are in the detail view.

Each line or block marked `›` is an **entry**: it opens its detail
view (5.5).

At 1280×720, the bars hidden (a sketch, not the look):

```
                         [ the title, as the start menu draws it ]

                                     MADE BY
                                   すごいジャン                          ›
                                   sugoijan.dev

                                 WITH THE WORK OF

                                    Beatucada                           ›
                     Music  Kurio Prokos
                    Charts  Timo Kitsune · Daniel Rotwind · Chriszo ·
                            Marukomuru · DJGRS
                  Graphics  Jose Varela

                                  Into My Dream                         ›
                     Music  Lagoona (Andreas Viklund)
                    Charts  Daniel Rotwind · -YOSEFU- · 48productions ·
                            K.TURN · Chriszo · Marukomuru
                  Graphics  Kevin Turner · Step Revolution

                          Some Things Must (OutFox Edit)                ›
                     Music  Sevish
                    Charts  Daniel Rotwind · Sevish · -YOSEFU- ·
                            Sudospective · Marukomuru · Chriszo ·
                            Jack5 · Kaede · Ario
                  Graphics  Jack5

                                   Sweeteners                           ›
                     Music  Jack5
                    Charts  Jack5 · Daniel Rotwind · Marukomuru
                  Graphics  Lirodon

                     From OutFox Serenity and its contributors

                                    Noteskins
              Alpha-Arrows  Aozora Tori                                 ›
                  CF_ALLOY  Peter Lawrence                              ›
                 CF_CHROME  Peter Lawrence                              ›
                CF_VIBRANT  Peter Lawrence                              ›
                      Dake  hanubeki                                    ›
                    DanOni  tickle                                      ›
                     Delta  shakesoda                                   ›
                Peters-DDR  Peter Lawrence                              ›
          Peters-DDR-Vivid  Peter Lawrence                              ›

                               An announcer voice
                  Readings  テレビ西日本 (TV Nishinippon)                  ›

                                   BUILT WITH

                     Fonts  Iosevka · Noto Sans CJK JP · Dosis          ›
                     Video  FFmpeg · zlib · wasi-libc · compiler-rt     ›
                      Code  StepMania · danoniplus · Etterna's MinaCalc ›
                            · Noto Sans CJK JP
                     Emoji  Noto Emoji · region-flags ·                 ›
                            Wikimedia Commons · todobanderas.com
          The dancing hand  Dan Ulrich · MZiemys                        ›
                 Libraries  Rust and its 170 libraries                  ›
                     Tools  Blender · SkinCraft · Kokoro-82M            ›
                            and 11 more
          Speech synthesis  Kokoro-82M                                  ›
         Coding assistants  Claude · Codex                              ›

        TWITCH, the TWITCH Logo, the Glitch Logo, and/or TWITCHTV are   ›
        trademarks of Twitch Interactive, Inc. or its affiliates.

                                 SPECIAL THANKS
                               Zoe and Zoe's chat                       ›
                    for always testing it during livestreams

                                   Source code                          ›
                                     Privacy                            ›
                                  Terms of use                          ›


                             Thank you for playing!
```

(Updated for round CR1d, 2026-12-13, section 11: no licence's name on
the roll, "Special thanks", the game's entry "Source code" since round
CR1b, and the thank-you line in the logo's Dosis, larger.)

On a phone held upright the same lines in one column, each label
above its names rather than beside them.

Notes on the sketch:

- **Names** are the records' spellings after `people.toml`'s `also`
  joins a person's spellings (stage 1): "-YOSEFU- in a Dream" is
  -YOSEFU-'s, "Jack5 (edit DanielRotwind)" is Jack5's and Daniel
  Rotwind's. K.TURN and Kevin Turner stay two names: no record says
  they are one person.
- **A song's Charts line** is its charts part's holders and the authors
  its simfile's `#CREDIT` tags name (DJGRS, Kaede and Ario among
  them), in the records' order. "OutFox Serenity contributors", a
  holder of every song's charts, is the closing line of the songs.
- **Licences in the roll**: none since round CR1d (the maintainer's
  word of 2026-12-13, "including the license names on the credits might
  be a bit too much"). Until then the quiet line under a song named its
  parts' licences and "adapted", and a noteskin's and the readings'
  lines the same at their end. Every licence, change and notice is in
  the entry's pop-up, one press away (section 11 says why that is
  enough).
- **Special thanks** (round CR1d): `credits/thanks.toml`, the
  maintainer's words alone; a name opens a pop-up only where it has a
  page.
- **The shell's own build**: the Video line is the shell's (desktop:
  FFmpeg · zlib); the Libraries count is the shell's (170 in the web's
  file of 2026-12-08, 172 in section 1's of 2026-12-07, 367 on
  desktop); desktop adds "Song importer: Ruffle · Noto Sans · Noto Sans
  Math" after Code where its importer is built.
- **Code** names the projects of `THIRD_PARTY.toml`'s code and data
  that are not elsewhere in the roll: StepMania (three entries),
  danoniplus (two), Etterna's MinaCalc, the glyph of Noto Sans CJK JP.
- **Libraries** holds Rust's standard library first, then the crates
  (stage 1, 4.6).
- **Tools** are those whose output ships (accepted choice 14), from
  1.3's list: fourteen there (Kokoro-82M, misaki, pyopenjtalk, UniDic,
  Blender, SkinCraft, fonttools, uharfbuzz, ttf-parser, rsvg-convert,
  oxipng, sips, FFmpeg's encoder, SoundCraft), `credits/tools.toml`'s
  in stage 1. The roll names three of them and the count; the detail
  view names them all.
- **Twitch's line** is the trademark line verbatim, as a quiet entry;
  its pop-up has the rest of its text. The mark itself is never drawn
  in the credits (section 6).
- **The opening** is the game's title as the start menu draws it
  (`TitleMenu.Title`), so the roll starts with what the menu showed.
- **Made by** is his name alone (his choice); the address under it is
  the one link he named, opened from his pop-up. Whether it shows in
  the roll is choice 7 (section 9).

**Length**, estimated (not laid out by the game) with the page's
sizes: names 15 px on 22 px lines, a song's title 17 px, quiet lines
12 px on 18, headings 34 px, the sketch's gaps, a Latin character half
an em wide; a column 720 wide at 1280×720 with the labels in a 200 px
column beside the names, and 358 wide on an upright phone with the
labels above:

| | 1280×720 | Phone, 390×844 upright |
|---|---|---|
| Content | about 2,250 px: 3.1 screens | about 2,900 px: 3.5 screens |
| Rolled, until the last line is at the screen's middle | about 1,880 px | about 2,500 px |
| At 40 px/s (proposed, `Credits.Speed`) | about 47 s | about 63 s |
| At 30 px/s | about 63 s | about 83 s |
| Entries | 28 (29 on desktop) | the same |

Today's page is about 15 screens at 1280×720. The roll is shorter
because the detail (notices, files, commits, changes, the crates) moved
into the detail view. Under a minute is short for a game's credits,
and it is not lengthened.

**"Thank you for playing!" and after it** (his decision, 2026-12-12):
the last line, half a screen below the game's own lines, in the size of
a song's title (since round CR1d in the logo's Dosis ExtraBold, 30 px,
section 11). The roll stops when it stands at the screen's middle;
the bars and the scrollbar come in and stay; nothing hides again and
nothing loops. Back leaves.

**Privacy, Terms and the game's licence** (proposal): in the roll's
last part, as entries, just before the thank-you line: "Dito Dito
Infinito · MIT" (its pop-up: the source's address, the MIT notice and
its holder), then "Privacy · Terms of use".

- Not in the footer: the footer that comes and goes keeps its key
  hints, so nothing has to be looked for in a bar that hides.
- Reached from anywhere in the roll by End, the scrollbar's end or a
  flick; and outside the credits as today (Settings → General's rows,
  the multiplayer home's footer).

### 5.3 How it moves (proposal)

The roll is in one of five states:

- **Rolling**: the list moves up at `Credits.Speed` (40 virtual pixels
  a second), easing in from rest over `Credits.Ramp` (0.5 s) so it does
  not jerk. The header, the footer, the scrollbar and the menu's
  pointer are hidden. No focus outline.
- **Paused**: any activity (5.4) stops the list where it is. The bars
  and the scrollbar slide in from their edges, as the bars come in
  between screens (`Motion.Screen`, `Motion.Slide.Y`).
- **Held**: a detail view is open. The list does not move however long
  it stays open, and the bars stay shown. Closed, it leaves the list
  exactly where it was, the entry it opened focused; the idle time
  counts from its closing.
- **Ended**: the thank-you line at the middle. The bars come in and
  stay. Scrolling up and then leaving it idle rolls to the end again.
- **Still**: reduced motion (below).

From Paused, once `Credits.Idle` (3 s) has passed with no activity and
no pop-up open, the bars and the scrollbar slide out, the focus is let
go and the list rolls again from where it is: where the person
scrolled to, not where it stopped.

**One rule for the bars and the roll**, as he asked ("resume using the
same logic as when hiding the footer/header"), and the play's rule
reused: a play's quit button and volume show for `QUIT_LINGER` (2 s)
after the pointer moves (`ddi_session::play::quit_shown`, both shells).
Two differences, both proposals:

- **3 s rather than 2.** The play's corner is a button glimpsed while
  playing; here a person stopped to read a line, and the list moving
  away a second sooner makes them find it again. The play's 2 s is the
  other way (choice 3).
- **Touch hides too.** A play shows its corner throughout on a touch
  screen; here a touch shows the bars and they go again as a mouse's
  do, as he described.

**The opening.** The press that opened Credits is activity, so the
roll opens Paused: its bars come in as today, with the title and "Made
by" in view. After the idle time the bars go and the roll begins. The
title is what stands meanwhile; there is no rule of its own for the
opening.

**For tests and for the frames.** The position is a function of the
time and the activity: while Rolling it moves by the speed times the
frame's time; otherwise only by hand. On the harness's fake clock a
test reads exact positions. While Rolling every frame draws (the rain
already makes the start menu do so); while Paused the screen asks for a
frame at the idle's end (`Screen::wake_at`).

**Reduced motion** (Settings → Look's Reduced motion, "As the system"
included, `ReducedMotion::in_effect`): always Still.

- The list never moves by itself. It opens at its top.
- The bars and the scrollbar show throughout and never hide. Neither
  does the pointer.
- Every line is reached by hand (5.4). Scrolling jumps, with no inertia
  or easing.
- The rain stands still, as on the start menu.
- The thank-you line is simply the list's last line.
- Pop-ups come in with the fades alone, as every dialog does.

### 5.4 Input (proposal)

**Activity** is any event the UI handles: a key, a controller's press,
a mouse move, a wheel, a touch or a pen. `Ui::handle` already notes the
time of each (`last_input`, used for drawing ahead). The window's focus
and size are not activity. Neither is the hover changing because the
list moved under a resting mouse: no event comes for that, so there is
nothing to leave out.

| | Keyboard | Controller | Mouse | Touch |
|---|---|---|---|---|
| Stop the roll, show the bars | any key | any button | a move | a tap or a drag |
| Move by hand | Up and Down step from entry to entry (W and S, the number pad's 8 and 2, as on every screen); Page Up, Page Down a screen; Home, End | the D-pad or stick's Up and Down step; the triggers (LT, RT) and shoulders a screen | the wheel; the scrollbar | a drag; a flick glides on with the lists' inertia (`widgets/list.rs`) |
| Focus | the first key focuses the entry nearest the screen's middle and does nothing else (the start menu's rule, `Screen::defer_initial_focus`); then Up and Down step, the focused entry kept on screen | the same | the entry under the pointer, as on the start menu | none: a tap acts |
| Open | Enter, Space, Numpad Enter | South (and Start) | a click | a tap, once the list is stopped |
| Back | Escape, Backspace: up one level of the detail view, then close it, then leave | East | the header's Back; the detail view's Back | Back, once the bars show |

- **Focus on a moving list.** A focused entry stays focused while the
  list is stopped. When the roll resumes, the focus is let go, so the
  outline never travels off the screen; the next key focuses the entry
  nearest the middle again.
- Up on the first entry goes to the header's Back, as on today's page.
  Left and Right do what Up and Down do, as there.
- **A click opens at once**: the move that brought the mouse to the
  entry already stopped the list.
- **A tap on a moving list only stops it.** A moving line is easily
  missed by a finger, so it opens nothing; the next tap opens.
- **Hidden parts take no press.** The UI's hit-testing skips what is
  wholly transparent (`hit.rs`), so a tap where the hidden Back is
  shows the bars and presses nothing.
- **Escape and a pad's Back always work**, bars shown or not.
- **The pointer** hides with the bars and shows on the move: the theme's
  pointer (Settings → General's Cursor) not drawn, and the system's
  cursor hidden by the shell where it is the one chosen.
- Nothing new to learn: no key of the credits' own.

### 5.5 The detail view

Decided (2026-12-12, his accepted leanings): it does not roll and
scrolls by hand; the roll stays paused behind it, where it was, and is
returned to there; Back closes it, then leaves. The libraries never
show every licence text on one page: their entry opens a list, and a
library opens its own notice one level further inside the detail view,
Back returning to the list at the same place. The same one level
further serves wherever a detail holds several things.

His form, a pop-up, was "a suggestion"; the design is asked for the
best it can justify.

**Three forms considered** (proposal):

- **A. A pop-up over the paused roll** (recommended): a large dialog,
  the roll and the rain dimmed behind it as every dialog's ground dims
  what is under it (`dialog.rs`'s `shell`).
- **B. A panel beside the roll**: the roll's column moves left and a
  panel takes the right of the screen, as a list and its detail do.
- **C. A page of its own**: a screen pushed over the roll, the roll
  coming back at the same place when it closes.

| | A. Pop-up | B. Panel | C. Page |
|---|---|---|---|
| The roll seen paused behind | yes, dimmed | yes, beside | no |
| Room for a licence text at 1280×720 | about 700 × 620 | about 480 wide: a notice's 80-column lines wrap or are cut | the whole screen |
| On an upright phone | nearly the whole screen: the same design | no room beside: it becomes A or C there, a second design | the whole screen |
| What Up and Down move | the view's own rows; the roll is covered | ambiguous: the panel's rows or the roll's entries | the page's rows |
| Back | up a level, then closed, on the entry | the same, but the panel's focus and the roll's share the screen | the same, through a screen's leaving and coming in again |
| On the web | a dialog: its own history entries (`back_stack::Entries`), the page kept | the same | a route of its own, and the roll's state carried to a new page's UI (each web page has its own `Ui`) |
| What the UI core has | dialogs: focus, the ground, history entries | nothing for a side panel over a moving list | screens, but each return plays the roll's entrance again |

**Why A.** It is the one form that is the same on every screen, that
keeps the paused roll in view (what he pictured: "keeps the main
credits screen paused in the back"), and that the UI core already
carries: a dialog takes the focus, dims what is under it, has its
history entries on the web, and closes back onto the screen as it was,
with nothing rebuilt. B splits one screen's focus between two moving
things and needs a second design for phones. C gives the most room but
hides the roll, replays its entrance on every return, and on the web
needs a route and the roll's state carried across pages.

**The pop-up**, a `CreditDialog` (the name a proposal):

- the dialog's shell (`shell`: its ground, panel and title), as wide
  as `min(720, screen − 32)` and the screen's height less 96: one size,
  not fitted to its content;
- not `DetailsDialog` as it is: that one sizes itself to its
  paragraphs and zooms to fit the screen (`fitted_dialog`), with no
  scrolling and one page button. The plugins' and controllers' Details
  are a few lines; a licence text (the OFL's 90 lines, the LGPL's
  several hundred) does not fit it;
- inside, a column of page blocks (`page.rs`'s `Block`: text, muted
  text, links, mono text, entries) that scrolls by hand, with its
  scrollbar. The column's layout, its drawing of only what is in view,
  its stepping, scrolling and scrollbar are `page.rs`'s, moved into one
  widget both use (`PageColumn`), so calibration's menu keeps its page;
- input as 5.4's by hand: Up and Down step from row to row and scroll
  by lines where there is none; the Page keys, the triggers, the wheel
  and a drag scroll;
- a Back button at its top left when it shows a second level, and Close
  at its foot, first focused as in `DetailsDialog`.

**Levels inside it.** A level is a list of the things a detail holds,
or one thing.

- A row of a list opens its thing **in the same pop-up**: the row's
  level slides out to the left and the thing's comes in from the right
  (`Motion.Slide.X`; at once under reduced motion), and the title shows
  the way, "Libraries › serde" (the names data).
- Back goes up one level: the list comes back scrolled where it was,
  the row it opened focused. Back on the first level closes the pop-up,
  and the roll is where it was. Back once more leaves the credits.
- At most two levels: an entry's list, then a thing. No folds anywhere:
  today's folds open with Enter and close with Enter, while Back leaves
  the whole page; levels make Back "up one" at every depth.
- A licence the records give by its address (Creative Commons, Apache)
  is a link on its level that opens outside the game, as today. A
  notice the records carry is mono text on its thing's level, alone
  there: never two notices on one level.
- On the web each level is a step of the history (as Settings' section
  over its home, `Screen::back_steps`): the browser's Back goes up a
  level, then closes the pop-up, then leaves to `#/`.

What each entry's pop-up holds (a first level of one thing has no
second):

| Entry | First level | Second level, a row opened |
|---|---|---|
| すごいジャン | the name; Open page: `https://sugoijan.dev/`; his works made for the game as rows (Infinito, the two voices, the six skins' changes, the hand's rig) | a work: what it is, its licence, the MIT notice or CC0's link |
| A song | its title and source; its parts as rows (Music, Charts, Graphics), each with its people and licence's name; what was changed; Go to the song | a part: its people (charts by chart, in song select's words), the licence's link, where it is declared |
| A noteskin | its parts as rows (images, Lua, metrics…), each with who and the licence's name; what was changed | a part: its licence's link or the `LICENSE` text it ships |
| Readings | the reader, the corpus, the voice that learned from it, CC BY 3.0's link | — |
| Fonts | the three families as rows, and the SIL Open Font License as a row | a family: its files and copyright lines; or the OFL's text |
| Video | FFmpeg for this shell: its source and relinking; its components and licences as rows | a component, or a licence's text |
| Code | StepMania's three entries, danoniplus's two, Etterna's MinaCalc, Noto's glyph, as rows | an entry: what it is, its holders, source, commit and notice |
| Emoji | Noto Emoji, its flags, the flags of Afghanistan and Mauritania, as rows | an entry and its licence |
| The dancing hand | its references and their licences; its notice | — |
| Libraries | Rust's standard library, then the crates, as rows: a name, a version, a licence's name; the MPL crates' source line | a library: version, licence, source, and its notice alone |
| Tools | each tool as a line: what it made in the game, its link | — |
| Speech synthesis; Coding assistants | 4.7's words and the names | — |
| Twitch's line | its text verbatim | — |
| Song importer (desktop) | Ruffle, Noto Sans and Noto Sans Math, as rows | an entry and its notices |
| Dito Dito Infinito · MIT | the source's address; the MIT notice and its holder | — |
| Privacy, Terms of use | the text, in the UI's language | — |

**Presses to a licence text**, counted from an entry the list is
stopped on (with a key or a finger, stopping a rolling list is one
press more; a mouse stops it by moving). A licence named in the roll
counts 0 for its name.

| Kind | The roll | Round CR2's Variant A |
|---|---|---|
| The game's own MIT notice | 1 | 1 |
| Privacy, Terms of use | 1 | 1 |
| Twitch's trademark line | 0: in the roll | 1 |
| The maker's works' licences | 2 | 2 |
| Fonts: the OFL text | 2 | 2 |
| The video decoder's licences | 2 | 2 |
| A voice's readings | named: 0; its address: 2 | 2 |
| A song's part's licence | named: 0; its address: 3 | 3 |
| A noteskin's licence | named: 0; its `LICENSE` text: 2; an address: 3 | 3 |
| Copied code's notice | 2 | 3 |
| An emoji entry's licence | 2 | 3 |
| A Rust library's notice; the standard library's | 2 | 3 |
| Tools and assistants | none: courtesy (their pop-up: 1) | none |

Every licence text today's page shows has its place on this table; no
level holds more than one.

### 5.6 Words, levels and pictures

**Words.**

- Messages in `pages.ftl`, in English and Japanese: the headings (Made
  by, With the work of, Built with, Noteskins, An announcer voice),
  the labels (Music, Charts, Graphics, Readings, Fonts, Video, Code,
  Emoji, The dancing hand, Libraries, Tools, Speech synthesis, Coding
  assistants, Song importer), "adapted", "From OutFox Serenity and its
  contributors", "Thank you for playing!".
- Data (`UiText::data`): names, titles, licences' names, notices, the
  trademark line, the records' strings.

**Basic and Advanced** (accepted choice 9): the roll is the same at
both levels. Advanced adds the technical lines inside the pop-ups:
commits, folders, dates retrieved, files left out, SPDX expressions,
the decoder's configure flags, `THIRD_PARTY.toml`'s file lists.

**Pictures** (accepted choice 16; a later stage):

- a song's banner beside its block in the roll and in its pop-up (the
  four banners song select already caches);
- a noteskin's still in its pop-up, where the stills service runs (not
  on a phone's browser outside Settings, `chooser_stills::small`);
- none of people.

### 5.7 What it needs in the code

**The screen.** A screen of its own, `crates/ui/src/screens/credits_roll.rs`
(the name a proposal), read from the same `credits.json`. Not
`PageScreen`: that is a reading column with folds, and the roll moves,
keeps its own states, never folds and opens pop-ups. The pop-up,
`CreditDialog`, holds a stack of levels, each with its blocks, its
scroll and its focused row, so Back puts a level back as it was.
`ddi_ui::screens::credits::doc`'s blocks for each entry fill the
pop-ups at first, each fold made a row that opens a level (stage 2),
until they take 5.5's shape (stage 3).

**The bars**, read in `crates/ui/src/ui.rs`, `screen.rs` and
`screens/mod.rs`:

- Today a screen's header and footer are its own actors.
  `screens::transitions` gives the parts on `Edge::HeaderBar` and
  `Edge::FooterBar` the commands `BarsOn`, `BarsOff`, `BarsCancel` and
  `BarsStay`. The UI plays them only where the bars come or go between
  screens, deciding from `ui::has_bars` (the tree has `BarsOff`) and
  the next screen's `Screen::shared_bars()`. Credits' route has bars on
  the web (`route.rs`'s `has_bars`); the start menu has none, so today
  they slide in when Credits opens and out when it closes.
- **Hiding them on one screen while it stays** needs nothing of the
  UI's: the screen plays commands of its own on the same parts (the
  header's row, Back, the title, the footer and the scrollbar),
  `Bars.Hide` and `Bars.Show`, made with `transitions`' distances and
  times. Each starts with `finishtweening`, so a show during the
  entrance finishes it. They are played only while the screen is the
  current one and neither entering nor leaving.
- Hidden parts are transparent, so hit-testing skips them, and focus
  never goes to them while hidden: a key shows them first.
- **One change to the UI core.** Leaving with the bars hidden for a
  screen with bars (song select from a song's Go to the song, the
  browser's Forward on the web) would play `BarsStay`, and the next
  screen's bars would appear at once without sliding in. A screen says
  whether its bars show now, `Screen::bars_shown()` (true by default;
  the roll's false while they are hidden), and the UI's two decisions
  (`push_screen`'s and `keeps_bars`) read it beside `has_bars`, so the
  next screen's bars slide in (`BarsOn`). The web's carry-over from one
  page's UI to the next (`Ui::bars_kept`, `carry_bars`) follows the same
  decision. Go to the song is pressed from a pop-up, where the bars
  show anyway.
- **Two small reads for the screen**: the time of the last input,
  `Cx::last_input()` (the UI's `last_input`, private today); and a way
  to hide the pointer with the bars (the UI's pointer art not drawn,
  `Ui::pointer_shown`, and the shell told to hide the system's cursor
  where that is the one chosen).
- **The web's history and Back**: Credits stays one route, `#/credits`;
  its pop-up and each of the pop-up's levels are steps of the history
  over it (5.5); `router::back_target` still leads to `#/`. Nothing
  changes in the router. Whether a dialog can keep steps of its own as
  Settings' screen does (`Screen::back_steps`) was not checked; if not,
  that is the one addition here.
- **A phone**: the page's compact header (a back button and the title,
  no footer) hides and shows the same way.

**The rain**, read in `crates/theme/src/rain.rs` and
`crates/ui/src/screens/start.rs`:

- It is the look's component `TitleMenu.Background`: 50 outline sprites
  over one frozen Vivid field, its atlas `TitleMenu.Background`
  uploaded at 1024 px. The start menu moves it each frame through
  `Look::animate_component` at its background time, which it sets from
  `Cx::clock()` (the shell's clock, one for every screen) except under
  reduced motion, where the time stays at its start.
- A second screen needs the same three steps: build the component with
  its texture, animate it in `update` with `cx.clock()`, and say it is
  animating. Proposal: one helper in `screens/mod.rs` (`menu_rain`) that
  the start menu and the roll both call, so the theme's
  `TitleMenu.RainSpeed` and `TitleMenu.RainStrength` serve both.
- The particles are a function of that shared clock, so the rain
  coming from the start menu goes on exactly where it was: nothing
  starts over, and there is no seam between the menu leaving and the
  roll coming in. Under reduced motion both stand at the same moment.
- Its atlas is already one of the theme's essential images, loaded
  under the web's loader (`screens::essential_images`).
- **Readability**: a particle's alpha reaches about 0.37
  (`0.13 + depth × 0.24` at the theme's strength of 22), in muted
  Vivid colors, and the start menu's choices sit on plates. Proposal:
  the roll's column on a soft band, the theme's ground at
  `Credits.Band` (about 0.6) with soft edges (`softedge`), as wide as
  the column and its margins and as tall as the screen, the rain
  unchanged beside it. The other way, the rain weaker on this screen,
  loses what he asked for.

**Theme values** (`crates/theme/src/infinito.toml`, proposals):
`Credits.Speed` 40 (virtual pixels a second), `Credits.Idle` 3.0 (s),
`Credits.Ramp` 0.5 (s), `Credits.Band` 0.6.

### 5.8 What the licences ask, against the roll

Section 3's last column says "the item's page" and "the libraries'
page": read them now as the item's pop-up and the libraries' pop-up.
The paragraph under the table points at "5.2, Basic and Advanced",
which is 5.6 now. Row by row:

- **CC BY 3.0, CC BY 4.0, CC BY-SA 4.0** (the songs, Delta, the
  readings, the hand's chart reference, the two flags). Every creator
  of a song part, a noteskin and the readings is named in the roll
  itself, in full; so are the two flags' authors (the Emoji line) and
  the hand's chart reference (Timo Kitsune, under Beatucada). The
  licence's name, its link, the work's source and its changes
  (CC BY 3.0 §4(b)'s credit for an adaptation; CC BY 4.0
  §3(a)(1)(B)) are one to three presses away in its pop-up, each on a
  level of its own; since round CR1d no longer also in the roll
  (section 11: CC BY lets the credit be given in any reasonable manner,
  a linked resource included).
- **MIT, BSD, ISC, Unicode, StepMania's licence, Apache-2.0** (notices,
  NOTICE files): in the pop-ups, each notice alone on its level where
  the folds held them all on one page; on desktop
  also the files beside the game (`CREDITS.md`, `THIRD_PARTY_RUST.md`,
  `LICENSES/`), unchanged.
- **OFL-1.1**: the fonts' pop-up shows its text; the web serves it
  beside `fonts/` (stage 0).
- **LGPL-2.1-or-later**: the video decoder's pop-up, its source,
  relinking and texts.
- **MPL-2.0**: the libraries' pop-up says where their source is (stage
  0), on its first level beside the list.
- **Twitch's guidelines**: the trademark line verbatim in the roll.
- **CC BY 4.0 §3(a)(3)** (a credit removed on request): `people.toml`'s
  `omit` takes the name out of the roll as from everywhere else.

**Does a roll weaken anything?** No licence asks that a person reads a
notice, only that it comes with the game and can be found. Each is at
most three presses from a line the roll shows (5.5's table). Where a roll could weaken that, and the answer:

1. **Moving text cannot be read.** Any input stops it, the bars and the
   scrollbar come back, every line is reached by hand, and under reduced
   motion it never moves.
2. **A person may never open an entry.** They still see every creator
   by name in the roll itself, which the page before showed only
   between notices; each work's licence is one press away in its
   pop-up (the roll named them too until round CR1d, section 11).
3. **The end is behind time.** End, the scrollbar or a flick reach it;
   Privacy and Terms are also in Settings and the multiplayer home.

Nothing the licences ask is weakened.

### 5.9 What it costs on the web

- **The wasm**: one screen, one dialog, the column moved out of
  `page.rs`, a few dozen messages in two languages; no new crate.
- **The fetch**: as today, `credits/credits.json` when Credits opens
  (40.7 KB gzip, 256 KB raw), never at boot. The title, the header and
  the rain show while it loads; the roll starts once it is in.
- **The rain**: its atlas is already loaded for the start menu. Fifty
  sprites a frame, as there.
- **Pictures**: the four banners song select already caches; one still
  per skin's pop-up, under the stills service's budget.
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
  decided; never drawn in the credits.
- The privacy note's and terms' texts, and their pages on the site.
- The start menu's Credits, the web's `#/credits` and desktop's
  `--screen credits` open it, as today.

## 7. What it does not do

- Name anyone the maintainer has not named for tier (a).
- Give the maintainer a role (his choice of 2026-12-12).
- Decide whether any store's disclosure applies, or read any store's
  policy. 4.7 states the records.
- Fetch avatars or pictures of people, or anything from the network.
- Change any licence, record or third-party credit text.
- Translate names, titles, licences, notices or the records'
  modification strings.
- Play sound. Item 5 (music on the main menu) is not designed here.
- Loop the roll: it stops on its last line (his decision of
  2026-12-12).
- Credit imported songs, skins or announcers the player brings. Their
  credits are theirs, shown where song select shows a song's credit
  today.

## 8. Stages

| Stage | What | Tests | Size |
|---|---|---|---|
| 0 (built) | Section 2's fixes (round CR0, 2026-12-11; below). | xtask unit tests; `generated_credits_parse`; CI's freshness check; the `qps-ploc` walk | small |
| 1 (built) | The data and the generator, no visible change. Rust's standard library credited (its licence and notice, per target as the toolchain ships it). `kind` on `THIRD_PARTY.toml` entries; the tier table; obliged and courtesy (4.6); `credits/people.toml` with 4.5's entry (a name and a link, no role); `works`, `also`, `credit_as`, `omit`; `platforms` on every kind; structured chart credits; `credits/tools.toml` with the tools and the assistants; `made_with` where 4.7 finds it; each work's licences and whether it was adapted, as the roll shows them. New JSON fields with serde defaults, so today's screen reads the new file. | xtask unit tests for every check of 4.4 (an entry with no tier, an unknown key, an `also` that matches nothing, a role outside the list, a courtesy entry with a licence text, an obliged entry without one); the JSON parses in `ddi_ui`'s test; `CREDITS.md` gains the standard library and the tools | small to medium |
| 2 (built) | The roll: the screen over the rain, its lines and entries, its states (5.3), input (5.4), reduced motion, the bars and the scrollbar hidden and shown, the pointer hidden with them; `Cx::last_input`, `Screen::bars_shown`, `menu_rain`; the theme values. The pop-up in its final frame (`CreditDialog` over `PageColumn`, moved out of `page.rs`, its levels and Back), filled at first from today's blocks for that entry, each fold made a row that opens a level: no fold and never two notices on one level, and nothing lost when it ships. The messages in English and Japanese. | the harness on a fake clock: the bars hidden and the list moving by speed × time after the idle time; any key, move, wheel or tap stopping it and showing the bars, the roll resuming after the idle time from where it was left; the first key focusing the entry nearest the middle; a tap on a moving list opening nothing; no movement however long a pop-up stays open, and the list where it was when it closes; the end reached, the bars shown and staying; under reduced motion no movement at all and the bars throughout; leaving with the bars hidden for a screen with bars sliding that screen's bars in; Back from a library's notice landing on its row of the list, scrolled as it was, then closing the pop-up, then leaving; the `qps-ploc` walk joining the roll and one pop-up of each kind; desktop offscreen pictures of the roll's start, its middle and a pop-up over it, at 1280×720 and upright; the web by the verify skill at `#/credits`, the roll's state and position read from `__DDI_DEBUG.ui.theme` | medium |
| 3 (built) | The pop-ups' own content, 5.5's table: the groups' lists and their things, a song's and a noteskin's parts, charts in song select's words, Advanced's lines, Go to the song. | the harness: 5.5's press counts at every entry; Back landing on the row it came from at both levels; a long notice and the desktop's 367 crates scrolled to their ends by keys, a pad, the wheel and a drag; calibration's menu unchanged (`page_tests.rs`); the web's history going up a level first | small to medium |
| 4 | Pictures: the songs' banners in the roll and their pop-ups; the noteskins' stills in theirs, where the stills service runs. | offscreen pictures; the stills' ownership tests (a still given up when its pop-up goes) | small to medium |
| Later, if wanted | The Rust notices in a file of their own; a filter in the libraries' pop-up; the title kept in its place from the start menu as the roll comes in. | | |

Each stage ships alone. Stage 2 changes the screen and brings the
pop-up's levels; stage 3 changes only what the pop-ups hold.

**Stage 1 was built in round CR1 (2026-12-12).** `credits/people.toml`
(4.5: the maintainer's name, its Latin letters, his link and his works,
and the spellings the records give one person, `also`) and
`credits/tools.toml` (the tools whose output ships, each with the record
that says so, and the coding assistants) are read by `gen-credits`;
`THIRD_PARTY.toml`'s entries carry `kind`, `group` (the roll's line),
`project` (the name it shows) and a mark's `trademark`. The JSON gains,
with serde defaults, each entry's `obliged`, each song's `charts`
(author, layout, difficulty, meter and the people it names), each font's
`family` (its name table's, its weight left out on the roll), each video
component's `short`, `rust_std` and `roll` (`ddi_library::credits::Roll`:
the people and their works with their notices, each song's licences,
"adapted" and its parts' people, the collections, the noteskins'
and the reading's lines, "Built with"'s groups, the tools, the models
from the announcers' `made_with`, the marks, the game's own notice).
Rust's standard library is credited from the installed toolchain's own
notices (`share/doc/rust/COPYRIGHT-library.html`'s short version and
in-tree files, and `licenses/`' texts of the licences they name); its
out-of-tree dependencies are left to that file, which lists them with
the toolchain's build tools' and does not say which are compiled into
which target. `CREDITS.md` names the standard library in words that do
not change with the toolchain, and the tools. The checks of 4.4 refuse
an entry with no tier, an unknown key, an `also` no record writes, a
work that is no record or not the person's, a role outside the list, a
courtesy entry with a licence text and an obliged entry without its
notice (xtask's `credits::roll` tests).

**Stages 2 and 3 were built in round CR1 (2026-12-12).** The Credits
screen is a roll (`ddi_ui::screens::credits_roll::CreditsRoll`, both
shells: the web's `#/credits`, desktop's `--screen credits` and the
start menu's Credits) over the menu's rain (`screens::MenuRain`, the
start menu's too) on a band (`Credits.Band`), its lines made from the
JSON's `roll` alone. It rests until nothing has been pressed or moved
for `Credits.Idle` (3 s), then rolls at `Credits.Speed` (40 px/s),
eased in over `Credits.Ramp` (0.5 s), with the header, the footer, the
scrollbar and the pointer hidden (`Screen::bars_shown`,
`Screen::hides_pointer`, `Cx::last_input`; the UI core's bars kept only
while a screen shows them). Any key, button, wheel, move or press stops
it where it is and shows them; a finger on the moving roll only stops
it. It stops for good on "Thank you for playing!", the bars shown.
Under reduced motion it never moves and the bars stay. Up and Down
move between the entries (the first press focusing the one nearest the
middle), Page Up and Down, Home and End, the wheel and the scrollbar
scroll; Enter, a confirm or a tap opens an entry's pop-up
(`credits_detail::CreditDialog`), over which the roll stays still. The
pop-up holds a page's column (`page::PageColumn`, the `PageScreen` in a
column-only mode, so calibration's page is unchanged) and its levels:
a row opens the next level in the same pop-up, its title "Libraries ›
ab_glyph 0.2.32"; Back goes up a level, then closes the pop-up (the
roll focused on its entry as it was), then leaves; on the web each
level is a step of the history (`Screen::back_steps` of the base and
its dialogs summed). The roll's state is published as
`ThemeState::credits` (`__DDI_DEBUG.ui.theme.credits`: `state`
rolling, paused, held, ended or still, `scroll`, `end`, `bars`,
`entries`, `focus`, the pop-up's `levels`, `rows` and `links`).

Its content (stage 3) is `credits_detail::level`, a level a key
(`person:0`, `song:2/part:charts`, `group:6/crate:ab_glyph`), and
`every_key` walks them all. With the generated credits every licence
text is two presses away at most and every link three (the libraries'
pop-up, a crate's row, its notice; a font's family; an announcer's
work), and the test `every_obligation_of_the_page_before_is_in_a_pop_up`
holds every notice, link and source line of the page before
(`sample::credits_page`, kept for that and the page widget's tests) to
be found in some pop-up of the same JSON, web's and desktop's. A song's
pop-up has its parts, each a row to its holders and links, its charts
named as song select names them, and "Go to the song", which opens song
select on it as the play history does (`MenuPlace::go_to`); at Advanced
its commit, folder and what was left out, and the video decoder's
configure flags.

Where it differs from sections 5 and 6, and why:

- A noteskin's parts link their licences on its first level: the
  records keep each part's licence by name and link, no licence text,
  so there is no level to open.
- A library that ships two licence texts (four on desktop) shows both
  on its one level, not one level each.
- The pop-up focuses its first item when it opens, not Close, so the
  presses counted above are the presses a person makes (Enter's; the
  libraries' pop-up put the MPL libraries' source links before its
  rows, eight Downs on the web's to the first, until round CR1b made
  them a row of their own, section 10).
- Privacy and Terms are two lines of the roll's last part, beside the
  game's own line.
- The roll's headings are written in sentence case, the theme's way.
- The Japanese wording needs five characters the Japanese faces lack
  (協, 朗, 献, 章, 貢): `xtask l10n fonts` was not run in round CR1, since
  it runs `pyftsubset` through `uv`, which this round was not allowed to
  use; `just l10n-check` fails until it is run.

Lengths with the generated credits, the roll from its title to the
thanks, as the tests' text measures it: 1,741 px at 1280×720 (3.4
screens, 44 s at 40 px/s) and 2,377 px on a phone held upright at
390×844 (3.3 screens, 59 s); desktop's 1,763 and 2,417 px; in headless
Chrome the web's 1,797 px (45 s) and 2,433 px (61 s).

Stage 0 was built in round CR0 (2026-12-11). The songs' records keep
the licence's own link in `url` and the declaration's page in
`declared`. `CREDITS.md` and the screen show both; the screen's
Japanese label needed 宣, so the Japanese faces were cut again
(`xtask l10n fonts`).
`THIRD_PARTY.toml`'s `platforms`, which section 8 puts in stage 1, came
early: it keeps the importer's two Noto entries off the web.

**What stage 0 changed on the screen**, since the maintainer could not
see it:

- Each song part has a "license" link and a line naming where its
  licence is declared; Dosis is among the fonts, which link the OFL;
  the MPL libraries name their source; the hand's entry shows its real
  commit and a link per licence; desktop's video paragraph describes
  its own helper.
- All of it is inside entries far down a fifteen-screen page, and
  nothing near its top changed: stage 0 fixed what the licences ask,
  not the screen's look.

## 9. Choices for the maintainer

### Decided on 2026-12-12

His words are quoted whole above ("The maintainer's choice
(2026-12-12)"). He decided:

- **No role for himself**: "there isn't any sort of group
  organization". His name alone under "Made by" (4.5).
- **The link**: if one is shown, `https://sugoijan.dev/`.
- **The roll**: the credits roll by themselves and can be scrolled by
  hand. This overturns the first version's "no roll now".
- **"Thank you for playing!"** at its end.
- **Hidden bars**: the header, the footer and a scrollbar come in on a
  touch, a cursor's move (and a key) and go again after a while with no
  activity; activity pauses the roll, which resumes by the same rule.
- **The rain**: the start menu's outline rain behind the credits.
- **Details from the entries**: the entries stay interactive; one opens
  its details while the roll stays paused behind, in a view that does
  not roll. A pop-up was his suggestion, not a decision (5.5).

And, in his further words of the same day, accepting the coordinator's
leanings ("Other than that your leanings seem good"):

- **The roll may be short**; nothing is added to fill it.
- **The detail view does not roll and scrolls by hand**, and the roll
  is returned to where it was.
- **The libraries never show every licence on one page**: their entry
  opens a list, a library its own notice one level further, Back to
  the list at the same place; the same one level further wherever a
  detail holds several things.
- **People by name in full where there is room**; the groups of many
  things (libraries, tools) one entry each.
- **Up and Down** step from entry to entry and pause the roll; **Enter**
  opens; **Back** closes the detail, then leaves.
- **Reduced motion**: the roll never moves by itself and the bars stay
  shown.
- **The end**: after "Thank you for playing!" the roll stops there with
  the bars shown, no loop.
- **Nothing a licence asks for is weakened** by living behind a detail
  view (5.8).

### Accepted on 2026-12-11

"Your recommendations seem good." He accepted the first version's
recommendations of this section, except the screen's shape, which he
steered, and "no roll now", which he overturned on 2026-12-12:

- the tiers' names;
- the judgment calls (4.3);
- the people in (a) are his to name;
- no authors of Rust libraries beyond their crates;
- Credits keeps Privacy and Terms;
- the order within a tier;
- Basic and Advanced the same items, technical lines at Advanced;
- stage 0 first;
- "Go to the song";
- one credits file;
- tools named only where their output ships;
- `CREDITS.md` kept by kind;
- pictures for songs and noteskins.

He also decided that coding assistants are credited, as a disclosure
too.

### Decided on 2026-12-12: the open choices

He answered the nine choices this section held open, in these words:

1. **The detail view's form**: "Yes. Let's go with that and adapt after
   testing." A large pop-up over the paused roll (5.5, form A).
2. **Levels inside one pop-up**: "Yes."
3. **The idle time and the speed**: "Yes." `Credits.Idle` 3 s,
   `Credits.Speed` 40 virtual pixels a second.
4. and 5. **The disclosure lines**: "While I am considering publishing
   on Steam, it will not be published with the TTS-generated
   announcers, they will be replaced by actual recordings from people
   I'm bringing in. But I do stand behind that no generated artwork."
   The Coding assistants line is built as 4.7 words it. The Speech
   synthesis line is built from the announcers' records (their
   `made_with`), never written by hand, so it goes when the voices are
   replaced. A store release is planned with recorded voices.
6. **The negative statement about the game's own pictures**: he stands
   behind it ("no generated artwork"); it is in the Coding assistants'
   pop-up as 4.7 words it.
7. **The name and the address**: "I don't quite like it maybe just use
   `すごいジャン (sugoijan)` so people who don't read Japanese can read
   it (this is the only place where this might matter, I don't want to
   use this type of writing everywhere, or maybe we can even vary this
   credit in particular with the display language), and put the link
   only in the pop-up." No address in the roll. `credits/people.toml`
   gives a person's `name` and, where it is in another script, `latin`;
   a message for each language says how they show together (English
   "すごいジャン (sugoijan)", Japanese "すごいジャン"). It is a rule of the
   data, not a case of his alone. The link is only in his pop-up.
8. **The licences' names in the roll**, with "adapted": "I think that's
   reasonable."
9. **Privacy and Terms** in the roll's last part: "This seems good too."

Not answered, and left as this design has them: "K.TURN" and "Kevin
Turner" stay two names (no record says they are one person), and the
libraries' count is the generator's.

## 10. Round CR1b: the maintainer's first test (2026-12-13)

The maintainer tested the roll on 2026-12-13 and wrote, in these words:

> I've tested the current credits. It's a good start, but it's not
> pushable yet. These are my notes about it:
>
> - The scroll bar should be to the right of the screen, instead of
>   being to the right of a sort of "<div>" that has a certain width
>   which doesn't span the whole screen horizontally.
> - When I click on "Dito Dito Infinito - MIT", the pop-up's first item
>   crops the border when hovering on it.
> - I think it's missing all the content, maybe it's read dynamically,
>   if that's the case I think it should be compiled-in instead of
>   loaded in runtime. I only see 3 entries: "Dito Dito Infinito - MIT",
>   "Privacy" and "Terms of use", all after empty "With the work of" and
>   "Built with" sections, the "Made by" section is missing as well.
> - I don't think the hover effect looks good on the roll, it stretches
>   too wide and makes entries look like buttons, maybe dropping the
>   colored border and making the "button" not stretch to the "<div>"
>   size
> - I don't like the "MIT" in "Dito Dito Infinito - MIT" entry, I think
>   it adds little, maybe the whole entry could be named "Source code",
>   since "MIT" is just a detail about the code and people not familiar
>   with code licenses could mistakenly interpret as the the project
>   having some relationship with the MIT university.
> - When clicking on "Credits" right away from the main menu, it starts
>   paused and it only starts scrolling after the 3 second wait, I think
>   it could start scrolling right away, even better would be if the
>   "Dito Dito Infinito" logo and the background didn't need to
>   transition, and instead only the menu buttons transition off and
>   the credits immediately start rolling from the bottom, it's fine if
>   there's some blank space between the logo and the first entry
> - When the roll finishes, it should stop scrolling, but I think the
>   stop should be eased and also it should not trigger the
>   scrollbar/header/footer to show, those still should only show after
>   some input
> - The mouse sensitivity seems a little bit high

What changed, note by note:

1. **The missing content.** What he saw is what the screen made of a
   details file without a `roll`, as `gen-credits` wrote it before
   stage 1: the headings with nothing under them and the game's three
   lines (`the_compiled_roll_is_whole_whatever_its_details` reproduces
   it with such a file). The most likely way he got one: desktop's
   `cargo run` reads `target/credits/credits-desktop.json`, which only
   Trunk's hook or a `gen-credits` by hand writes, so a file from
   before round CR1 stays; on the web a cached `credits/credits.json`
   (its address carries no hash) gives the same. The roll is now
   compiled in: `gen-credits` writes each build's roll,
   `credits/roll-web.json` and `credits/roll-desktop.json`
   (`ddi_library::credits::CompiledRoll`: the roll and its key, the
   first 16 hex digits of the SHA-256 of its JSON), committed, the
   same on every machine and toolchain (no path, no day, no rustc
   version; `a_roll_names_no_toolchain_path_or_day`), checked fresh by
   `gen-credits --check` (CI's deploy job); each shell `include_str!`s
   its own. The details (notices, licence texts, the crates) stay a
   file read at run time; it names the roll it belongs to
   (`roll_key`), and the screen takes it only with that key
   (`Credits::over`). Where it is absent, unreadable or another
   build's, the roll is whole and a pop-up says "This entry's details
   could not be read." (its title and the roll's own lines still
   there); the web fetches it again each time a pop-up opens while it
   is absent, desktop warns once a run in `ddi::credits` with the
   command to run. Tests: a stale, a missing and a mismatched file;
   details coming in while a pop-up is open; every tier of both
   compiled rolls with entries and no heading without lines, an empty
   roll included; the generated details belonging to the compiled
   rolls.

   Compiling the details in too, measured and not done: the web's wasm
   (release, `wasm-opt`ed) grows by 347,148 bytes raw, 47,713 gzipped
   (`-9`) and 30,268 with Brotli (`-q 11`), loaded at every start,
   where today the same data is a separate file of 347,053 bytes
   (50,396 gzipped, 31,813 Brotli) fetched only when Credits opens.
   Desktop's binary (`--profile desktop`, LTO off as the native
   benchmarks build it, without the importer) grows by 544,896 bytes,
   79,687 gzipped as an archive holds it, where today the file beside
   it is 535,771 bytes (75,129 gzipped) read only when Credits opens.

2. **The scrollbar** is at the screen's right edge (`Roll.Bar`, 8 px in,
   2 on a phone; the menus' screens get no safe-area insets from the UI
   core, so none is applied), at 1280×720 and 390×844
   (`the_scrollbar_is_at_the_screens_right_edge`, and desktop's
   offscreen test). The pop-up keeps its own.
3. **The outline cut at the pop-up's first item.** A pop-up's column is
   clipped at its top, and its first item sat at its top edge, so the
   active outline's line and gap (6 px) were cut. The column now starts
   its items below that room (`PageColumn` in a dialog). The test walks
   every item of every level of every pop-up of the sample and the
   generated credits, and holds each item's outline inside the
   column's clip (`the_active_outline_lies_inside_the_clip_at_every_level`;
   without the fix it fails at the first item, 6 px over).
4. **Entries are not buttons.** No active outline on the roll's
   entries; a quiet plate, `Credits.Mark` (the text's color at 12%),
   hugs the entry's own words (`Credits.MarkPadX`, `MarkPadY`,
   `MarkRadius`), the same for the mouse, the keys and a pad. The
   pop-ups keep the outline.
5. **"Source code"** is the game's entry (`pages-credits-roll-source-code`),
   and its pop-up's title; the pop-up still has the game's notice, its
   licence's name and the source link.
6. **The entrance.** The roll moves from its first frame: the press
   that opened it is not counted (`Cx::activity` before it opened is
   ignored), and the idle time applies only after a person's later
   input; under the web's loader (a direct `#/credits`) it waits for
   the reveal (`Cx::holding`). From the start menu only the choices
   leave: the title stays exactly where it was (its `Off` emptied for
   that one exit) and the roll's title is drawn at the same place
   (`start::title_place`, the menu's own layout), the rain is the
   menu's at its size and on the same clock, and the credits come up
   from the screen's bottom, a screen's height of room between the
   title and "Made by". Tested on the harness at 1280×720 and 390×844,
   web and desktop (`from_the_start_menu_the_title_stays_and_the_roll_moves_at_once`).
   Leaving keeps today's transition (the roll slides out, the start
   menu comes in as usual): the reverse would need the start menu to
   take the title over from the roll wherever it has rolled to, which
   is not cheap. The bars are hidden from the first frame. On a phone
   a shade behind the Back button and the title, which comes and goes
   with them, keeps the roll's lines from showing through them.
7. **The end** is eased: the roll brakes evenly over `Credits.EndEase`
   (1.5 s) to stop with the thanks at the screen's middle, and the
   bars, the scrollbar and the pointer stay hidden; input shows them,
   and after the idle time they go again, the roll staying at its end
   (`it_eases_to_its_stop_and_the_bars_wait_for_input`).
8. **The mouse.** (a) The wheel scrolls by the same measure as the page
   screen, song select and Settings (the UI core's lines and pixels,
   unchanged; `the_wheel_scrolls_it_as_far_as_a_page` pins it). (b) A
   moving mouse counts as a person's doing only once it has moved
   `Pointer.Activity` (6 virtual px) within `Pointer.ActivityTime`
   (0.3 s), measured from where it was; a slow drift never adds up. A
   press, the wheel, a key or a pad counts at once
   (`a_mouse_stops_it_only_past_a_few_pixels`).

Also: the libraries' pop-up shows its list first, a line about it, then
"Source of the MPL-2.0 libraries" as its first row, which opens the
statement and its links one level further (one press, still within
three), then the standard library and the crates
(`the_libraries_list_comes_first_and_the_mpl_statement_a_row_away`).

Lengths now, with a screen's height between the title and the first
entry: in headless Chrome 2,277 px at 1280×720 (57 s at 40 px/s) and
3,260 px at 390×844 (82 s).


## 11. Round CR1d: the maintainer's second look (2026-12-13)

After rebasing and pushing round CR1b, the maintainer wrote on
2026-12-13, in these words:

> Rebased and pushed. Now, there are still some details I want to tweak,
> even though it's really good already. I think including the license
> names on the credits might be a bit too much. Also the background band
> behind the credits could maybe go or be made more translucid. Oh, I
> also want to add some sort of special thanks section, for now I want an
> entry for Zoe (https://www.twitch.tv/zoe_apple) and "Zoe's chat" for
> "always testing it during livestreams". And finally I want to make the
> "Thank you for playing!" text a little bit more special but still keep
> it simple, I'm not sure what would work best but I think using same
> font as the logo (Dosis?) and making it a little bit larger might work.

What changed:

1. **No licence's name on the roll.** A song's quiet line of its parts'
   licences ("CC BY-SA 4.0 · CC BY 4.0", "· adapted"), and the licences
   at the end of a noteskin's and the readings' lines, are gone; the
   roll's JSON no longer carries them (`SongLine` and `WorkLine` lost
   `licenses` and `adapted`, which nothing read any more, and the
   generator's `license_names` went with them). Every licence, its
   link, the changes and the notices stay in the entry's pop-up, one
   press away, as before: CC BY's credit may be given in any reasonable
   manner, a linked resource included, and the test that nothing the
   page before showed is lost still passes. A new test holds that no
   line of the roll names an SPDX identifier, a licence or "adapted"
   (`no_roll_line_names_a_licence`), while the pop-ups still show them.
   No line of another kind (the groups, the fonts) named a licence.
2. **No band behind the roll.** `Credits.Band` is 0, which draws no
   quad at all (the band is made only above 0). See "The band, compared"
   below for the pictures that decided it. The phone's shade behind
   Back and the title (round CR1b) stays: with the lines straight over
   the rain it is what keeps them from showing through the header's row,
   and in the pictures it does not read as a band.
3. **Special thanks**, after "Built with" and before Source code,
   Privacy and Terms of use: "Zoe", "Zoe's chat", and under them one
   quiet line, "for always testing it during livestreams". The data is
   `credits/thanks.toml`, written by hand (its header documents it): a
   `[[group]]` of `[[group.name]]`s with one `reason` under the group,
   so a reason belongs to one name (a group of one) or to several; a
   name's `link` (https alone) and `chat` (the name's chat, worded by
   the message `pages-credits-thanks-chat`, so that Japanese says it its
   way). The generator refuses an unknown key, an unknown reason, a
   group of nobody and a link that is not https; a reason is a key
   (`livestreams`) worded by `pages-credits-thanks-<key>`, so the
   reason is ours to translate and names stay data. Only a name with a
   link is an entry (`Entry::Thanks`): Zoe's pop-up has the reason and
   her page as a plain link, nothing fetched and no mark drawn; "Zoe's
   chat" is a plain line, not focusable. In Japanese: スペシャルサンクス,
   「{ $name }のチャットのみなさん」, 「いつも配信でテストしてくれて」
   (drafts, unreviewed). Nothing else was added: no other name, link or
   fact. Tests: the section and its entries in both compiled rolls, the
   pop-up's link, the keys through it (the last mark, then Zoe, then
   Source code), and `l10n_tests.rs`'s walk now walks to the roll's end.
   The same day, having seen it, the maintainer made the two names one
   entry: "I think "Zoe and Zoe's chat" could be a single entry, it
   makes sense with the link too since it links to the channel where Zoe
   and her chat can be found." A name's `chat` now words the person with
   their chat as one line (`{ $name } and { $name }'s chat`; in Japanese
   「{ $name }とチャットのみなさん」, a draft), the entry's and its
   pop-up's title; the reason stays the quiet line under it.
   Then: "I wonder if it would be better to use ゾイ instead of Zoe in
   the Japanese version, that's how people typically use there (although
   some say ゾエ)." A name may carry a `key`: the screen then shows the
   message `pages-credits-thanks-name-<key>` in its place, English's the
   name itself and Japanese's ゾイ (his word; a message so that the
   language's faces are cut for it and the check holds every language
   to it). A name without a key is data, the same in every language.
4. **"Thank you for playing!" in the logo's face.** The line is still
   the message `pages-credits-roll-thanks`, drawn in the theme's new
   display face, `fonts.display` = Dosis, Iosevka Term, system-ui (the
   look's `font_for("Display")`), the language's own faces after its
   first family (`ddi_l10n::font_stack`): Japanese shows in Noto Sans
   CJK JP Bold at the same size, the pseudo-languages through Dosis and
   Iosevka Term. 30 px at weight 800 (`Credits.ThanksSize`,
   `Credits.ThanksWeight`): above a heading's 22, well under the title;
   plain ink (the theme's `Text`), no Vivid paint, no rings. The eased
   stop still lands with the line's middle at the screen's middle: the
   end now centers the whole thank-you block, however it wraps
   (`the_thank_you_line_is_larger_and_centered_at_the_end`, at 1280×720
   and 390×844, reduced motion or not; in headless Chrome the roll
   stood at its end, scroll equal to end, in English and in Japanese,
   left to itself and under reduced motion).

   The face is `assets/fonts/Dosis-ExtraBold-latin.ttf`, a cut of the
   title study's `tools/title-design/fonts/Dosis.ttf` (the variable
   Dosis of google/fonts, its provenance in
   `tools/title-design/PROVENANCE.toml`, sha256 b2238eef…0e82 checked),
   made with fonttools 4.68.0 (`uv run --offline --no-project --with
   fonttools==4.68.0`, `SOURCE_DATE_EPOCH=1765584000`; two runs gave
   the same bytes):

   ```
   fonttools varLib.instancer tools/title-design/fonts/Dosis.ttf wght=800 --static --update-name-table -o Dosis-ExtraBold.ttf
   pyftsubset Dosis-ExtraBold.ttf --unicodes="U+0020-007E,U+00A0-017F,U+2013-2014,U+2018-201D,U+2026,U+2039-203A" --layout-features="kern" --name-IDs="*" --output-file=Dosis-ExtraBold-latin.ttf
   ```

   43,164 bytes (22,456 gzipped at `-9`, 18,867 with Brotli at `-q 11`),
   OS/2 weight 800; Dosis has no Reserved Font Name, so the cut keeps
   its name. Its provenance is a `[[file]]` of `assets/fonts/PROVENANCE.toml`
   from the title study's facts alone, `REUSE.toml` annotates it
   (OFL-1.1, "2011 The Dosis Project Authors"), and the credits' fonts
   pop-up shows the same notice as the title's credit (`Dosis-OFL.txt`,
   the fonts' new optional `notice`). Desktop embeds it with the theme's
   faces (`gpu.rs`'s `THEME_FACES`); the web copies it beside `fonts/`
   and asks for it only as the credits page is made
   (`web::text::load_display_face`, once a session): in headless Chrome
   it was not fetched on the start menu and was fetched on `#/credits`.
   The page's first bytes and the loader's list are untouched
   (`xtask check-boot` holds: 12,423 of 12,552 bytes gzipped; the built
   `index.html` names no Dosis).

**The band, compared.** Pictures in headless Chrome, under reduced
motion so that the rain stands at the same place in both builds, at the
same roll positions (songs, Built with, Special thanks), at 1280×720
and 390×844, with no band and with a band of 0.3:
the rain's outlines are thin and dim, so even where one passes right
under a line (at 1280×720 a glyph crosses the quiet label "Graphics"
under Sweeteners; on the phone glyphs run under the songs' names) every
line, the quiet ones included, reads as easily as over the bare ground.
A band of 0.3 hides those glyphs inside the column and leaves the column
a slightly darker strip, a difference one sees only side by side. No
line was hard to read without it, so none ships, as the brief asked
(the comparison's pictures are kept with the round's notes, not in the
repository).

**Lengths now** (headless Chrome, `end`: the roll's travel until the
thank-you line stands at the screen's middle): 2,399 px at 1280×720
(60 s at 40 px/s) and 3,338 px at 390×844 (83 s). Longer than round
CR1b's 2,277 and 3,260 although the licences' lines went: the songs'
four quiet lines were about 70 px, and Special thanks with its heading
and gaps, and the taller thank-you line, add about 190. 29 entries (Zoe
one more).
