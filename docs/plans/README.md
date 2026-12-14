# Plans

Each plan was written before its work and kept as the record of what was
built, how it was checked and what was left; `docs/PLAN.md` holds the
architecture, the decisions and the roadmap they belong to. Status as of
2026-12-11: each plan's changes since 2026-11-25 were read and its
entry brought up to date with them; what an entry newly says was
checked against the code too (the names, rules, rounds' dates and
revisions it cites). The entries of plans unchanged since 2026-11-25
(about thirty) keep that day's check against their plans and the code. Dates are each
plan's own (* its first commit).

## CPU player

Seven pattern skill multipliers now work in automatic mode on desktop and web;
balanced preserves existing inputs. Presets/custom vectors require no profiles.

- [CPU player](cpu-player.md) (2026-11-10): implemented; automatic analytical
  preparation for imported/bundled keyboard 4K charts, seeded strength controls,
  shared input motor/judge, native and browser integration checks. An
  opponent's ten levels (2026-11-12): the five strengths and five weaker
  ones with lapses, measured over local arcade packs, provisional.
  Absolute levels (`cpu-levels-v1`, 2026-11-13): abilities in real units,
  a row's demand from the chart, the ten levels rungs anchored by
  measurement; every multiplayer CPU plays them, and the solo CPU too
  since 2026-11-14 (level 5 where none is named, `--cpu-level`/`level=`;
  a prepared profile keeps its strength); provisional. The full chart (`cpu-play-v1`,
  2026-11-14): at a level a CPU plays holds, rolls, lifts and the chart's
  mines, its field drawn whole and its score its own; the levels' anchors
  unmoved; the hold model provisional. Round V (`cpu-levels-v2`,
  2026-11-17, room model revision 14): the levels measured again under
  round U's rule and given a person's shape (a lean of their own, hits
  that loosen long before notes are left out, breaks in bursts), read
  from the maintainer's kept plays as aggregates, fitted to targets
  stated first, ordered over the corpus; multiplayer measured before and
  after, not retuned; provisional.

## Multiplayer design

Built since 2026-11-10 (CPU practice, private online rooms, live stages
with attacks, the audience, the host's Twitch, a room's own songs, a
stage's battle plan made by the server; room model revision 25 on
2026-12-01), in short in `docs/PLAN.md`, section 5, "Multiplayer", with
its decisions (85–118, 120, 121, 125 and 129). The progress note is the
record of what was built, round by round; the design documents below it
(the battle design, the screens, the handoff) are the starting point as
written, overridden where their "Decided" notes or the progress note say
so.

- [Online play: the shared base](multiplayer-online-play.md) (2026-11-13):
  the contract for live online stages, built and tested in `crates/room`
  (`ddi_room::live`): one clock, one start, each competitor's moments and
  checkpoint reports gathered into one binary frame a tick, attacks decided
  by the room at deadlines from a battle plan that comes with the pick,
  settlement by the room; the fake room runs all of it. The server's and
  the game's fronts, the timing budget, the sizes and costs at 9, 33 and 73
  competitors, the views' delay (`live-v2`'s 100 ms ticks and a delay each
  device measures, half a second or less at typical latencies), a match's
  CPUs in online rooms (`online-cpus-v0`: computed alike on every device,
  reported for by the devices, the first report taken), and the open
  questions. Since round SP (2026-12-01, room model revision 25,
  decision 118) the server makes a stage's battle plan from the room's
  shared song with the same planner (`crates/battle-plan`), the members'
  offers its fallback; an offer by anyone but the picker or an operator
  stands once a second person offers the same plan (`plan-offers-v2`,
  round RM, 2026-11-30).
- [A room's own songs](multiplayer-room-songs.md) (2026-11-19): an online
  room's song list apart from each member's library, in four stages (the
  list; downloading ahead; everyone may add; choosing by the group); stage
  1 built (room model revision 17): hosts add and remove, uploads when
  added kept while the room lives, Room songs and My songs tabs, picks
  from the list; stage 2 built (still revision 17, released with stage
  1): every listed song downloaded ahead by default into a store of the
  room's own (Settings → Battle's Room songs ahead), the rows filled in, who
  has what over the live side; stage 3 built (revision 21): the owner's
  Who can add songs (Hosts or Everyone), a person's own songs added up to
  half the list and removed by them; stage 4 built (revision 22): the
  match rule Song choice (Host or Group) with Repeats, each player's
  choice, a host's own choice starting a countdown, the server's draw
  shown as a short reel (to the audience too), reviewed in round RL4b
  (the Ready window after the reveal, a stopped match's choices, a choice
  taken away told); round OC (revision 23): under Charts: Adaptive the
  pick or the draw names the song and each player starts on their own
  chart of it (chosen on the list or the Ready card, their usual
  difficulty where they chose none), CPUs on their level's. Since: the
  server's operator removes a reported song from a room's list (round
  AT, 2026-11-27), and on desktop a song a song source found is added
  without importing it (`source-plugins.md`, stage 3).
- [The host's Twitch in a room](multiplayer-twitch.md) (2026-11-20):
  built without Twitch itself, room model revision 18: round TW1 the
  model, Kick, the Twitch link and the mirror on the server behind a fake
  Twitch, Host options' rows and the emote proxy; round TW2 the chat (the
  pure crate `crates/chat`, the options, the layer under the field with
  its emote atlas, both styles, the scripted chat); round TW3 joined them
  (the room's ceiling, a device's trip for the chat's scope, the chat's
  rows behind a testing switch) and walked them for real on a local
  server with bots and two browsers; round TW4 the maintainer's
  decisions of 2026-11-20 (animated emotes on both shells, within
  limits read before decoding; Falling beside opponents' fields; emotes
  alone on a phone held upright; the chat over a work's back layers);
  round TW5 an ambient effect (every emote drawn by itself,
  `chat-overlay-v1`, over the whole screen behind the fields in the
  chosen style, three looks to choose from, and a global-emotes demo for
  the maintainer to run); round TW6 the live connection, built from the
  documentation and `barbed` and verified by the maintainer's own run
  (the server's subscribe route, each shell's own EventSub socket over a
  pure state machine, the channel's emote sets, the development script
  `--mp-dev-chat live` / `mpfakechat=live`, the run's report); the layer
  drawn over the dancing hand; round TW7 (2026-11-21), after the
  maintainer's run verified the connection on desktop, the chat
  available to players as a multiplayer feature alone (both options Off
  by default, none and no connection in singleplayer, one quiet line
  where it cannot run), the development override of the channel for
  administrators (`live:<login>`), the run's report kept in a file on
  desktop and the privacy note's paragraph; round TB (2026-11-22) the
  bans and the chat together (a second trip no longer gives up the first
  permission, desktop's second trip shows its code over Host options,
  one row no longer undoes the other) and permissions kept across
  sign-outs (a sign-in asks again for those the device used within 30
  days); round DE (2026-11-22) the live chat's connection kept for the
  room between its stages (the chat there from a stage's first frame)
  and the layer's limits tripled, `chat-overlay-v2`, measured against
  v1; round SD (2026-11-24) the room's chat setting followed at once
  during a stage; rounds BE and B8 (2026-11-24) the emote sets read
  through `barbed-emotes` 0.0.8; round RD (2026-11-25) a new room
  starting with the host's last choice, else Bans and Emotes, the bans'
  permission asked where a room is made (at its sign-in, or one trip at
  creation) and never where one is joined, the room made whatever
  Twitch answers, and the chat asking nothing of the host; round EM2
  (2026-12-04) emoji in a room's chat drawn as emotes from Noto's whole
  72-pixel set, bundled (11.7 MB), and round EM3 (2026-12-05) every flag
  an emoji names, Noto's waved flags rendered 72 px (0.6 MB); round ES
  (2026-12-07) every emote at its image's own shape, and no chat left
  behind a Settings picture that did not ask for one. Round BM
  (2026-11-25) was the maintainer's run of the ban mirror against real
  Twitch with a second account: joins, kicks, picks and blocks kept out
  as built; a timeout followed by a kick let the person back in during
  the timeout, its cause not found by reading, the server's reading of
  Twitch's times made stricter, its checks logged and a retest written
  down; a room's every end for its member one notice. Round RT
  (2026-11-25, decision 121): a ban or a timeout heard in the room's chat
  makes the room ask about that person again; round RD2 (2026-11-25) a
  declined trip and an ended access; round SF (2026-12-01) a clear heard
  while the person was away asked once they are back. Not yet run
  against real Twitch: the web's chat sockets, a clear in practice and
  the other items of "Still unverified". A streaming host's Twitch bans and blocks
  keeping people out of the room (the host's token on the server, checked
  at join, ticket and each pick; room model revision 18), a host's or
  co-host's Kick behind a Moderate toggle, and the host's chat behind
  the play on each
  member's device, across the screen or falling, emotes or messages
  (each device's own socket to Twitch, subscribed by the server with
  that person's token, so no chat passes through us and the game holds
  no Twitch token; four emote providers, a proxy behind each for when
  direct access fails); what was measured of the emote hosts' CORS, what
  a spike has still to confirm, and the maintainer's thirteen answers.
- [The audience](multiplayer-audience.md) (2026-11-13): watching a room
  beyond its members, counted and not listed: who is audience (a link of
  its own, offered at the member bound), the public view, relays against
  the room's own sockets and cached segments with the platform's numbers
  (relays recommended), four coalesced frames a second, the bounds and
  costs at 1,000 to 20,000 seats; the contract built and tested in
  `crates/room` (`ddi_room::audience`, `audience-v0`, the fake runs it);
  the server's and the game's work lists. The game's side built
  (2026-11-13): arriving by the link on both shells, the seat's page,
  desktop watching its stages behind the room, the members' count and
  the owner's closing, bots as audience (the progress note's "The
  audience, the client front"); then the web's watched stage, a seat's
  end said over the play, the music's delay moved stage by stage
  (`audience-view-v1`), a 73-player stage through the session and the
  fake's links answered as the server's (its "The audience, what the
  client front left").
- [Multiplayer prototype progress](multiplayer-prototype-progress.md)
  (2026-11-10, to round PC of 2026-12-05): what the prototype has
  actually built and tested, a dated section a round, kept apart from the
  design studies below; at its end "Provisional choices" and "Open
  questions" (30 rows of the first marked decided, retired or answered
  in round HY, 2026-11-25), and after them the rounds since. Since the
  rounds listed in this entry: the room's own songs (revisions 17, 19,
  21, 22), the host's Twitch (18), Top score (`attacks-v4`, 20), each
  player's own chart under Adaptive (23), the review's fixes and revision
  24 (2026-11-24), round HY's hygiene, a room's ends for its member (BM)
  and the operator's removal of a song (AT), the terms of use (TU, TU2,
  decision 120), the plan offers reviewed (RM), the server's battle plan
  and revision 25 (SP, 2026-12-01), and the stage's corner and level
  miniatures (PC, decision 129); each is a section of its own there. A
  room's rules and settings moved into Settings (round ST3, 2026-12-01)
  and the stage's results' reveal and standings (rounds AN and SR) are
  recorded in `ui-levels.md` and `theme.md`. M1: the shared room, match and stage model
  (`crates/room`). M2: the CPU-practice room on both shells, behind a hidden
  switch until 2026-11-14 (now reachable from the start menu by everyone;
  feedback round D), bound to the model's local
  authority, songs from the library through song select's pick mode. M3:
  stages played against engine-judged CPU opponents (a taps-only copy,
  provisional gauge survival), the intermission, the match's results and
  the next match. M4: the battle's announcer lines as their own category
  (`battle …`), spoken in a stage under a provisional voice policy, shown
  beside the field where no line said them; listed by the studio, no
  recordings. M5c: invite-only online rooms on both shells against the
  private server (Twitch sign-in, make, invite preview, join, the room
  bound to the server's authority through `ddi-room`'s online adapter,
  reconnects, roles). M5d: the host's song shared with the room through
  song sharing under the room's upload grant (`crates/share-protocol`, the
  contract the server shares), each member loading it from the share by
  its digest, Start as one command, each stage played on every member's
  device and ranked by the room from the players' own (self-reported)
  runs, to the match's results. M6 (first look): the CPUs' miniature
  fields in practice, drawn by the player's own skin from each CPU's
  stream of judged moments, with measured costs; M6b: their combo and
  life gauge as the play's HUD's, the field band's look, the hand behind
  the field, nine players, and a development-only practice far beyond the
  cap. M7a: the multiplayer home as the start menu's column with every
  planned entry (the unbuilt ones grayed), sign-in at the footer's right
  and asked for where needed, and the header and footer staying put from
  screen to screen everywhere. M7c: the hand larger behind the field, no
  heading beside the play (the battle's moment in a status line), the
  sides' whole height for the miniatures, and turns where not everyone
  fits. M7b: the maintainer's match flow: song select is the room (the
  host's pick starts or continues the match; the others follow the host's
  resting song, shared ahead), Rules first on entering, readiness on the
  stage's prompt (Ready, its countdown, the players; the stage starts once
  all are ready or at the deadline, the rest sit out), standings after
  each stage, a named CPU roster. M8a (the maintainer's attack decisions
  of 2026-11-11): the ruleset a match rule everyone plays (ITG FA+ by
  default), points shown as decimals, attack power earned by timing and
  shown above life (a checkpoint ledger in `ddi-room`; development only),
  and battle shocks judged beside the chart in the player's own play
  (`ddi_engine::battle`, safe sections per chart; a development trigger).
  M8b (development only): full bars launch eight-shock attacks at
  checkpoints by policy (Spread for everyone so far) from each target's
  lead, one at a time against anyone until they recover; CPUs receive
  shocks and answer them by level; miniatures show them; the incoming
  warning and the waiting line; settlement waits for the last attack.
  The DDI ruleset's round 3 (2026-11-12): rooms play DDI alone, with its
  Difficulty and Boos as match rules; attacks a match rule (Off by
  default, set in Rules, in CPU practice; not in online rooms yet); a
  shock a mine that locks its lane, placed by margins; ranking by life,
  then the proportional score; each opponent's score and locked lanes on
  its miniature; the ten CPU levels and the attack rates measured again
  under DDI; the reduced-motion stall of a stage's prompt found (the UI
  core's idle wake) and fixed.
  Round 3b (2026-11-12), after the maintainer's first test: the mostly
  black room after Stop match found (the web's history entries for
  dialogs) and fixed; the score a room shows and ranks by is the sum, a
  CPU's on the chart's scale (`CPU_SCORE_V0`); "Timing difficulty";
  shocks aimed beside the lane's notes (`placement-v2`); no recovery
  and chained attacks (`attacks-v1`); a battle's shocks drawn by a
  skin's `Tap Shock` (Infinito's shock arrows), a chart's mines as
  mines; the attack rates measured again.
  M8 round 3 (2026-11-12): attacks On by default where they are
  offered (CPU practice; the maintainer after testing them), still a
  rule of the match; each player's own attack policy (Spread,
  Retaliate, Leader) in the room's model, chosen on the stage's prompt,
  shown on the players' lines and changeable during the play (Tab, a
  controller's View, a tap on its label by the power bar), from the
  next checkpoint and kept in the play's log; who attacks whom for the
  player's own attacks (a line through the side space with a pulse, the
  opponent's miniature outlined while the attack lasts, a chained one
  quieter, the attacker and the target kept in view beyond the cap);
  the attack moments told in the status line (their two announcer lines
  not in the lines' table yet), and the stage's standings with attacks
  sent, taken and shocks stepped on a line and the player's own battle
  summed up.
  One picker at a time (2026-11-12): the room names who chooses its
  songs (its owner at first); only they see their own list, rest on
  songs for the room and pick, everyone else following; an operator
  takes the pick over at once with Pick songs and has their own list,
  place and search back; it goes to the owner (or nobody) when its
  holder leaves, loses the role or is gone too long; a room from before
  it chooses as it did. And the room's song select shows nothing of a
  view until the room says who the player is, then brings it in once,
  a change of hands one swap. A room's host (2026-11-12): what the
  room does when its host goes is a room setting ("If the host leaves":
  pass it on, to a co-host or whoever joined first, or close the room),
  applied when the host leaves and when they are away past the
  reconnect grace; the host's Host options in the Players pop-up (Make
  co-host, Remove co-host, Make host); and leaving asks first where it
  costs something (the host always; players, the picker and co-hosts
  during a match), from Back, More, the browser's Back and tab close,
  and the desktop window's close and Quit; CPU practice is never asked
  about, and a practice left with a match running is forgotten
  (2026-11-13). Watching a stage (2026-11-13, CPU practice first): a
  member chooses Play or Watch for themselves, a watching host still
  hosts, and where every person watches the CPUs play alone; a watched
  stage is a grid of everyone's fields over the whole screen, or one
  competitor followed (Tab, a press on a field) in the play's own
  field's place with the others beside it, drawn from the competitors'
  streams of judged moments, to results that name the stage's winner; a
  player out of a stage watches it on from their own dimmed field and
  can skip to the results, and leaving a stage's play forfeits it and
  comes to the same view.
  Provisional choices and open questions listed. Step down (2026-11-13): the match rule At zero life: Out / Step down, an easier chart of the song from a bar ahead instead of going out, in practice and live rooms, measured. Adaptive charts (2026-11-13, replacing it): the match rule Charts: As picked / Adaptive, steps down at zero life and up after four clean bars (above the picked chart too), a stage ranked by the score as earned, in practice and live rooms, measured. Attacks, version 2 (2026-11-13): an attack over once placed, attacks chained without limit one safe section after another (`attacks-v2`), "Last standing" before "Stage won" (`settlement-v1`), the warning counting those placed behind, the pile-ups measured and a limit proposed. Round D1 (2026-11-15, room model revision 11): the early step up eased (`adaptive-v4`), a competitor who left a stage marked and ranked last, a snapshot saying each competitor's chart, the operator's Close this room, five rooms a person, a signed-in viewer's join guard; server and frontend deploy together, the server first. Round P1a (2026-11-16, inside revision 12): DDI's combo part ranks stages, `adaptive-v5` (a normal step up after six bars). Feedback round AA (2026-11-19, room model revision 15): "Your sign-in ended" only for a session that ended (a ticket's expiry as its request re-signs it; a 4401 asks for a ticket first; a room's address opened by someone never in it says so), joining during a match plays its next song not begun (On by default), open-ended matches (Stages: Open, a last song, End the match now), and under Adaptive a failed player plays on to the song's end ranked under the survivors (On the easiest chart: Play on, the default); server and frontend deploy together, the server first. Round AC (2026-11-19, room model revision 16): When life runs out under both chart rules (Play on, the default), a forfeit never shown with a letter (QUIT) and no percent below 0 %, an open match's last song marked on its Ready card (opened by `battle final stage` since round AF, the same day, which took round AC's `battle last song` out again, recordings included), a stage begun past its late join watched as a spectator, a retrying download holding the Ready window to its loading grace, a session ending during a stage keeping the socket until it settles, and CPU practice alone waiting for a hidden page; server and frontend deploy together, the server first. Round AF (2026-11-19, no model change): `battle final stage` for an open match's marked last song as for a counted match's last stage, `battle last song` removed with its recordings, and a room's chart row with a fixed place per chart, up to eight.
- [CPU practice and private-room prototype handoff](multiplayer-prototype-handoff.md)
  (2026-11-10): the maintainer authorized parallel implementation of these two
  flows while the original design lane continues. Separates selected constraints,
  working defaults and unresolved contracts; includes suggested slices, repository
  integration points and acceptance walkthroughs. The
  [copyable handover prompt](multiplayer-prototype-prompt.md) starts that work;
  [six archived mockup studies and seven logic checks](../../tools/multiplayer-design/README.md)
  preserve the reviewed examples. Documentation/snapshots only in this handoff,
  with no game/server implementation or claim of validated balance (as
  handed over; what was built from it is the progress note above).
- [Multiplayer navigation and screens](multiplayer-ui.md) (2026-11-09): first
  menu tree and layout draft for discovery, hosted/automatic/local rooms,
  preparation, play/watch, intermission and match results. Separates room phase,
  participation, readiness and connection; includes compact/large-room behavior
  and announcer contexts. Twitch sign-in is selected for online identity, with
  return-to-room, cancellation and reauthentication states; no game-managed
  passwords/registration. Latest mockups fuse lobby, playlist and standings,
  reuse the song-select wheel for the host's entire local library, put Rules in
  a pop-up and model automatic sharing through the existing shared-song service.
  Includes the signed-out invite and return-to-room flow, personal stage
  evaluation, and a proposed host-triggered readiness deadline that makes
  unready participants sit out a stage instead of stalling it. Updated mockups
  include automatic advancement with a disconnected host, watching co-hosts,
  admin assistance without a playing slot, and owner-only controls. Automatic
  ownership transfer defaults Off and requires acceptance when enabled.
  Admins can watch or request a playing seat; holds and readiness remain separate
  from ownership. The play/watch study adds a single incoming warning, separate
  automatic power indicator, faithful opponent miniatures around normal gameplay,
  elimination-to-spectator transition, winner completion and a 128-player layout
  study. Miniatures preserve the followed player's display settings and enlarge
  into the spectator field; transport and large-party density remain proposals.
  The quieter HUD study puts power above life in every field, makes score optional,
  reduces incoming cues and compares the hand behind the note band. Electrical
  attack examples add committed-target curves, a traveling shock-arrow pulse,
  recipient highlights and a reduced-motion treatment.
  Ending examples distinguish pending hazards from confirmed victory, let the
  survivor finish, show stage-by-stage match points and shared ranks, and return
  to the same room with fresh readiness and waiting-player admission. Historical
  results remain available without blocking the next match's start.
  Reconnect examples add stale remote previews, conditional same-stage recovery,
  confirmed disconnect forfeits, watching and next-stage return, missed starts,
  same-account Twitch recovery and unavailable/interrupted room distinctions.
  Reconnect timing and attack-history validation remain provisional.
  Entry examples connect the multiplayer home to public-room discovery,
  automatic search/gathering with CPU fill, and local CPU practice. They include
  admission rechecks after sign-in, loading deadlines, no-human-ready behavior,
  offline song/CPU setup and a representative stage start; no services or bot
  simulation are implemented.
  The 2026-11-10 room-settings study adds creation, public/invite-only access,
  CPU seat/profile configuration, locked current-match rules and explicit
  next-match drafts. It validates incompatible rules and capacity, preserves
  readiness for access/future changes, and rechecks saved proposals at the match
  boundary. All changes remain design mockups.
  The study itself is proposed layouts and local mock interactions; the
  maintainer's decisions are recorded in it as dated "Decided" notes
  (2026-11-11 and 12; on 2026-12-01 the Rules pop-up and Host options
  went into Settings' This room and Battle → When you host, round ST3),
  and what was built from it is in the progress note.
- [Multiplayer battle](multiplayer.md) (2026-11-08): provisional experience
  design; proposed Room → Match → Stage vocabulary. Persistent rooms run finite
  matches of one or more songs (four proposed by default), with overall rankings.
  New players wait for the next match unless the host enables late entry, which
  earns nothing for missed stages and gets no compensation. Stage resets by
  default, optional persistent elimination, public/invite-only hosted rooms,
  automatic public rooms with CPU fill and local CPU practice. Eight participants initially, 100+ as a design
  target. Automatic mine attacks, non-spending accuracy-based weakening, recovery,
  winner song completion and distinct stage/match announcer events. A
  [placement-points study](../research/multiplayer-scoring.md) compares stage wins
  with consistent high placements; moderate podium bonuses are the preferred
  provisional default. Mixed-skill exploration now focuses on adaptation without
  prior skill knowledge: chart switching, a protected opening and bounded attack
  earning; manual handicaps and teams alone do not meet that launch constraint
  (2026-11-09). Design proceeds
  while the simulator develops independently; no validated battle default yet.
  (The design as of 2026-11-08 to 11-10: what was built differs, such as
  73 competitors rather than eight and the eight-player award table for
  every field; `docs/PLAN.md`, decisions 85–115.)
  CPU/private-room prototype implementation was authorized separately on
  2026-11-10 through the handoff above. Builds on the [exploration](../research/multiplayer.md), reference
  comparisons and the six [simulation scenarios](../research/multiplayer-simulations.md).

## Noteskins and Lua

- [Noteskins](noteskins.md) (2026-10-10): done; Lua and models in their own
  plans. Left: OutFox's `global/` skins, per-game extras. StepMania
  noteskins drawn as StepMania draws them: lookup, metrics, actors, events,
  import.
- [Running noteskins' Lua safely](lua.md) (2026-10-11): done 2026-10-12,
  with presentation extensions 2026-10-20 (`HoldUseDroppedState`,
  `HitX`/`HitY`, `TapJudgmentsPerNote`). Left: native ops for simple
  commands, modfiles (scripted backgrounds run on the same host since
  2026-10-21, their own plan). Round LT (2026-11-30): a slow device no
  longer costs a skin its Lua ("Slowness is not the skin's":
  `lua-strikes-v1`, `lua-frame-v1`, loads limited by their fuel in
  turns); round SF (2026-12-01) the same for an announcer's
  `announcer.lua`, its fuel deciding on every device, in turns on the
  web.
- [Hardening a fork of piccolo](piccolo-fork.md) (2026-10-11): done;
  published as `lunita` on crates.io. The brief and definition of done for
  the sandboxed VM.
- [Bundled noteskins](bundled-skins.md) (2026-10-12): done, with Peter
  Lawrence's skins (2026-10-12/13) and `DanOni` (2026-10-20) added since;
  Peters-DDR Note/Vivid combined with color and explosion options, and a
  raster center, derived holds/rolls and layered mines added (2026-10-22).
  The SVG skin developed as Spiral Base, now Infinito, replaces Dito as the default
  (2026-10-25); its original color variants and procedural controls are
  retired. Procedural arrows remain an internal fallback, drawn as
  Infinito's shapes made light (PLAN.md decision 80, 2026-11-03).
- [3D models](models.md) (2026-10-12): done 2026-10-13. Later: a depth
  buffer, lighting. MilkShape meshes, materials and bones.
- [StepMania 3.9 and OpenITG noteskins](legacy-skins.md) (2026-10-13):
  done 2026-10-13. Later: NotITG's Lua mods if a skin needs them.
- [Noteskin previews](skin-preview.md) (2026-10-13): done; Options'
  preview is now the UI core's field preview (`ui-core.md` 6.3). Later: a
  preview per skin, lifts and fakes in the demo. `#/skin-preview` and the
  demo chart.
- [Noteskins on Dancing☆Onigiri layouts](danoni-skins.md) (2026-10-13):
  done 2026-10-13. Skins draw every built-in layout, the onigiri lane
  included.
- [Noteskin authoring with SkinCraft](noteskin-authoring.md) (2026-10-20*):
  reference. SkinCraft lives in its own repository; this covers the shared
  crates it pins and how to test API changes against it.
- [Skin parameters](skin-parameters.md) (2026-10-21): done. Skins declare
  controls in their metrics (our extension), kept per skin, read by
  their Lua and shown under Arrows. Infinito declares Vivid (default),
  Rainbow and Flat colors, optional per-note charge timing, onigiri, mine shape, receptor fill and hit-effect
  controls (2026-10-25); its original asset variants and procedural controls
  are retired. Since 2026-11-26 a parameter is Basic or Advanced
  (`Level=Basic`; Infinito's Note colors Basic, 2026-11-27), and a bundled
  skin's parameters are worded by the game's messages in every language
  (2026-11-28).
- [Noteskin SVG](noteskin-svg.md) (2026-10-24): done as far as it goes:
  steps 1, 3, 4 and 5 done, step 2 (vello_cpu) measured and not adopted,
  steps 6 and 7 taken over by the components plan. One
  rasterizer on both shells (a worker on the web), vello_cpu measured,
  what images cost shown, bounded filters, raster quality apart from
  logical size; its material steps taken over by the components plan.
- [Noteskin components and materials](noteskin-scene.md) (2026-10-25):
  steps 1 to 5 done; left only showing a part's bindings in SkinCraft
  (SkinCraft's own repository). Step 1 done (materials as shaders: long notes about 30
  times fewer quads), 2 done (components and bindings; SkinCraft's view of a part's bindings left), 3 done (a
  skin's own materials: Infinito's gradient as one), 4 done (long notes and
  lifts), 5 done (explosions as instances). Infinito's taps/fakes, receptors,
  holds, rolls, lifts and judgment effects are ported; its SVG, WGSL and Lua
  sources are bundled in `assets/noteskins/dance/Infinito/`.
  SVG components with named parts posed per note
  from the engine's clocks, materials as the skin's own bounded WGSL
  shaders; takes over the SVG plan's material and material-part
  metadata steps.
- [Infinito's wave as its own material](infinito-wave-material.md)
  (2026-10-30): done 2026-10-30. Infinito already draws its holds, rolls and
  lifts with its own WGSL; the unused `*Material*` metric family, the
  built-in wave shader and the stencil hold paths only they reach go.

## Charts, layouts and play

- [MSD chart ratings and a skill radar](msd-ratings.md) (2026-11-18):
  built: Etterna's calculator (MinaCalc 527) translated for four keys
  (`crates/msd/`), checked against upstream's own build
  (`tools/msd-oracle/`) to the bit on nearly every chart; behind two
  options Off by default, MSD in the numbers' place and a skill radar on
  song select, rated in the background (a worker on the web, a thread on
  desktop), never during a play, cached by chart digest. Round Z1: the
  radar in the chart ladder's place under a row of chart buttons, its
  numbers always shown, a line where a chart has none; the web's rating
  started on every route. Round Z2: the DDI estimate (`crates/rating`) as
  a third choice, a try, its matched-level skill profile on the radar. Partial profiles show each
  qualified skill in the validated note bands and mark inactive and unavailable skills;
  which skills qualify widened through 2026-12-11 (the 1,201–3,200-note band, and with
  mines the 901–1,200-note one), as the estimator's README and this plan say.
  Round AD (2026-11-19): the estimate to a tenth everywhere it shows.
  Round SLB (2026-11-20): the radar always there (no option), the DDI
  estimate the default, rated for everyone; From the song draws the
  Groove radar (StepMania 5.1's radar values, `ddi_chart::groove`).
  Song select's new song side, list and a room's players panel:
  [song-navigation.md](song-navigation.md), "The song's side", "In a
  room".
- [The DDI estimate](../../crates/rating/README.md) (`crates/rating`,
  2026-11-18*): no plan of its own; the crate's README is its record. The
  game's own estimate of an imported dance-single chart's level (1 to
  19) with a score curve and skill profiles, within the note counts it
  is qualified for; the default chart rating since round SLB
  (2026-11-20, `msd-ratings.md`).

- [The DDI ruleset](ddi-ruleset.md) (2026-11-12): rounds 1 (the
  engine), 2 (the screens: Options' rows, the default with the move
  from ITG, the words and score in play, the results, lamps and bests,
  kept plays judged again), 3 (multiplayer: rooms play it alone, its
  Difficulty and Boos match rules, a battle's shock a mine that locks
  its lane) and 3b (the maintainer's first test: the summed score in
  rooms with a CPU's on the chart's scale, the label "Timing
  difficulty", `placement-v2`, `attacks-v1` without recovery and with
  chains, a battle's shocks drawn by a skin's `Tap Shock`) built
  2026-11-12, and 4 (2026-11-13: one set of tier colors, white to red,
  for words and hit effects; the judgment words in the player's
  language; shock avoidance a CPU's eighth skill axis); the targeting
  choice (M8 round 3, 2026-11-12) and attacks in online rooms
  (2026-11-13) built since, in the multiplayer progress note; a study of putting combos into the
  score (2026-11-16), then combos counted in it (2026-11-16,
  `ddi-combo-v0`: a combo part, a Combo line on the results, kept plays
  judged again); a study of counting the combo toward the percent and
  the grades, beside other rulesets (2026-11-17), then round U (2026-11-17,
  room model revision 13, `ddi-percent-v1`: a Miss −120 and a mine −50,
  the percent nine tenths accuracy and one tenth combo, the letters
  moved, an Accuracy line and the next letter's line on the results,
  kept plays judged again); round GH (2026-12-05, `next-hint-v1`): that
  line the smallest step to the next letter of every kind of change,
  exact over the combo's course. Our own
  ruleset, the only one in multiplayer and the default for normal play:
  W0–W5 on a 1/120 s grid (1/144 Hard, 1/90 Easy) with early and late
  words, FFR-style life and Boos (off by default), a 1,000,000 score or
  percent with an absolute score beside it, holds credited by whole
  seconds, mines that lock their lane, grades to Absolute Dito with
  floors, DDR-style full-combo lamps with three FFR-style flags.
- [Announcers](announcers.md) (2026-11-03): done 2026-11-03 (decision
  81). StepMania-family announcer packs imported on both shells, chosen
  in Options with a voice bus of their own, and spoken where StepMania
  5.1 speaks them (in play, on the results, on song select), Etterna's
  two names included; a few lines of our own in the same layout,
  documented for pack authors in `docs/announcer-lines.md`. Packs of our
  own made with Kokoro, `Mr. Clank` and `ガキンさん` (every line, from
  `tools/announcer-design/pack.toml` and `pack-ja.toml`), bundled
  2026-11-06; since 2026-11-17 one built-in announcer of the two, on by
  default and speaking the game's language (a Language row, Mixed),
  settings with it Off or the old packs moved to it once with a notice
  for those who had it Off, and announcers as pools of takes resolved
  by the player's choices, which a pack's `announcer.lua` may build once
  at load (a take for several lines, switchable tags, parameters); the
  built-in runs on its own script. Louder since 2026-11-12:
  made through the announcer studio's tidy, the one leveler, whose
  chain (`announcer-level-v3`: a phase rotator, a compressor, a limiter
  that has little left to do) brings them to about 3 LU under the
  music's loudness, the loudest it reaches smoothly (provisional until
  listened to; an audition set of levels is made by `kokoro.py
  loudness`). Effects under audition 2026-11-15: SoundCraft's race,
  arena and stadium treatments beside the original, matched in loudness
  in both languages, with and without music (`effects.py`). Feedback
  2026-11-16 selects `stadium-soft` and the lead "Here comes the next
  challenge.…" after an endings comparison (`pack-endings.toml`). All 217
  English sounds use that lead; both packs (433 sounds) include the effect
  through `stadium.py`/`stadium.json`, then the shared gain/limiter finish.
  Opening-call durations are preserved; other tails are bounded to 0.6 s.
  Studio and generation now share the Rust stadium processor, with the
  approved captured EQ/room responses and saturation, without SoundCraft.
  The studio exposes an optional saved Stadium switch for preview, scenes
  and exports. The web loads response data only when used. Both packs
  were regenerated through Rust and all 433 files passed the final audit.
- [Announcer studio](announcer-studio.md) (2026-11-06): done (the draft;
  the web's page at `#/announcer`; the scenes on song select and the
  results, 2026-11-07; the scenes in play, desktop and the encoder,
  2026-11-08; one page logic for both shells, and packs in several
  languages with tags and recordings said for several lines, written
  with an `announcer.ini` and a script and checked by the game's reader,
  2026-11-18);
  web first, for authors who only play the game. They record with their own
  app; the recordings are picked or dropped onto their lines, with
  examples in English and Japanese, tidied, and each line heard in a
  staged scene of the game (song select, a play, the results). The pack
  is exported as a zip that Add songs imports as it is: tidied takes in
  Opus, the browser's encoder first and `rusty-opus` behind it;
  StepMania's formats only under an Advanced checkbox, off by default. Desktop follows with its
  pickers, no drop.
- [Announcer revamp](announcer-revamp.md) (2026-12-13): design in
  progress (round AV). Part 1, the announcer as it is: the data path
  from a pack to the voice bus, when each line is said in a play, a
  battle stage, the results and song select, every constant and line,
  what it knows of the player, and what exists against the maintainer's
  six characteristics. Part 2, the design's first draft, nothing decided: the layers (facts, moments, one director for every place, lines, the voice), classes and cuts, one player model for difficulty, trouble spots and song select, a hidden evaluation, the retort, the trace, open choices, questions for the maintainer and a build order. Round AV2 (2026-12-14): the director's core, `crates/voice-director/`, called by nothing yet, and its study page, `tools/announcer-design/director/` (section 2.18); no open choice decided. Round AV4 (2026-12-14): the study's results reveal the grade as the game times it, one timeline from a play's end into its results (section 2.20); three open questions, nothing decided. Round AV5 (2026-12-14): the maintainer's D1 to D4 on the results (reduced motion's waits, no line over the end line, a skip skipping lines, Settings silencing them) in the core and the study, StepMania's end-to-evaluation timing researched (`docs/research/announcers.md`, 2.5), and a proposal for the results' lines under DDI (section 2.21); O17 to O19 open. Round AV6 (2026-12-14): the maintainer's proposal of a line for the play's lamp before the grade's, built in the study beside AV5's order with its provisional lines, and candidate pronunciations of the game's name made for him to choose from (section 2.21); O20 and O21 open.
- [Play HUD](play-hud.md) (2026-10-29): done; accepted study ported
  to the shared renderer and checked offscreen. Life trails, Iosevka type,
  combo tiers and still title watermark. The life gauge four lanes wide
  over the field and filling from the middle out, on a curve, since
  2026-11-06. The music's volume beside the quit button, pointer only,
  since 2026-11-19 (round AB); none in a room's stage on a touch screen
  (round AD). The score counting toward its value (round AN,
  2026-11-28). The quit button and the volume in the screen's top-left
  corner in every play (round PC, 2026-12-05, decision 129), the
  watermark shown over a stage's miniature behind it.

- [Pump layouts](pump.md) (2026-10-13): done (ticked holds 2026-10-14,
  pump skins 2026-10-16, every bundled skin's own center 2026-10-22).
- [The play history](play-history.md) (2026-10-16): done, replays and the
  ghost included (decision 49); importing plays in `phase-10.md`; the
  history screen across every song (round HS, 2026-12-09) built, opened
  from Freeplay's song select (More and H), never a room's or a share's;
  a found song's plays kept with where it came from (`source-plugins.md`,
  round PH, 2026-11-27); a play whose song is gone or whose chart
  changed shown from its summary alone (round DW, 2026-12-10).
- [Phase 10](phase-10.md) (2026-10-21): importing plays done; FFR
  levels (SWF and text `beatBox`) imported on both shells, played by
  FFR's rules (`ffr`, in `rulesets.md`) where each chart is left to its
  game, timed as R^3 times them (its half frame and music start,
  2026-10-22). Left: their music against a real level's.
- [The chart editor](editor.md) (2026-10-21): done but for two minor
  items (its "Left": notes inside warps and overlapping holds not
  reported before a playtest; cache-only song tags not kept). The
  `.ssc`/`.sm` writer, notes and timing with undo, the screen on both
  shells (song select's E, `#/edit`), the field in the player's skin
  (an edit and a play view), listening with the metronome, tap-to-tempo
  and the music's overview, playtests, saving and the autosave, new
  songs from a music file done.
- [Additional chart versions](chart-simplification.md)
  (2026-10-18): done. DanOni 5/7/9A/9B charts converted to Single, Solo,
  Double and Techno 8-panel, marked as assisted; pump charts without the
  center, turned onto Single and Double, on by default (2026-10-24);
  by default only where a style lacks the difficulty, marked in song
  select (2026-10-25); pump single and 5 keys converted to each other,
  on by default, marked but not assisted (2026-10-25); At once, a play
  option replacing No jumps, which can keep jumps and leave out hands
  (2026-10-26); No stretch, a saved play option for all four double-mat
  layouts with hold-aware span filtering (2026-11-07).
- [Song-select navigation](song-navigation.md) (2026-10-20): done; the
  reference for the tuned timings of taps, pairs and holds, and for the
  search field from a controller (2026-10-22); favorite songs and the
  Favorites pack at the top of the list (2026-11-18); the heart on the
  typed f and a phone's Volume in More (2026-11-19, round AD); a list
  row's one level and best grade, or "NEW", for the chart Play would
  play (2026-11-19, round AE); the play history from Freeplay's song
  select, More and H (round HS, 2026-12-09).
- [Smaller chart and import format gaps](format-gaps.md) (2026-10-21):
  done: `.lrc` lyrics, jackets and CD titles, per-chart and preview
  music, background names with `,` or `=`, Korean and Chinese text.
  `#PREVIEWVID` shows in song select since 2026-10-22 (`lane-covers.md`).
  Zips in Deflate64, bzip2, LZMA and Zstandard since 2026-10-22.
- [Rules and options](rules-options.md) (2026-10-21): done (decision 55):
  StepMania's fail types, life and judge difficulty, ITG FA+, autoplay
  in the menus (found done), the event sounds, the battery.
- [More rulesets](rulesets.md) (2026-10-21): done (decision 57): DDR
  EXTREME's score, grades and windows, DDR A's LIFE4, RISKY, FLARE and
  FLOATING FLARE gauges with the FLARE rank and FLARE SKILL, LIFE4's
  lamps; `ffr` (2026-10-22, decision 58): R^3's windows, miss, Boos, raw
  and total score, life and flags; `ddr-x` (2026-10-22, decision 59):
  DDR X, SuperNOVA2's score, grades by the chart's difficulty.
- [Lane covers and the preview video](lane-covers.md) (2026-10-21):
  lane covers (Sudden+, Hidden+, both) done: drawn over the lanes,
  moved and hidden in play, kept in the play's log for replays.
  `#PREVIEWVID` imported, kept, and since 2026-10-22 played in song
  select's banner place on both shells.

## Presentation and video

- [Dancing hand in gameplay](dancing-hand.md): production extraction with three-second single-threaded planning for four-panel, dance-double eight-panel, Solo six-panel, DanOni five-key, seven-key, 9A and 9B, Pump single/half-double/double and Techno single8 charts (9B uses all nine tiles and air-time hazard clearance; the pre-rebase 2026-11-06 audit records 7,776 passes, 21 contact failures, three pose failures and 78 pose CPU timeouts; targeted Pump pose repairs clear those three original errors, with RUDE! still blocked by a later baseline contact rejection), accepted rendering, startup readiness, layout options and basic tests; under load (2026-11-14) its preparation keeps to its share of a frame (work counted on a coarse clock, resting when it falls behind) and `ddi_session::hand_load` (`hand-load-v0`) makes it lighter, rests it, then drops it for the play when frames run late. Research/audit/developer tools remain on the hand branch.
- [Double mat for the remaining hand layouts](hand-double-mat.md) (2026-11-07): No stretch preparation and the general Options toggle are implemented for dance-double, Pump half-double/double and DanOni 9A (either center can stand for Oni). Shared physical geometry and versioned offline pose plans are implemented. The bounded reach survey fits every No Stretch pair at 24 mm, with checked slow crossing, held and wide-jump studies. Explicit-geometry startup fixes the original floor failure without changing single-mat motion; periodic world-yaw smoothing/interpolation now clears all 12 variants natively and in headless Chrome/WASM. Approach-aware shared spots now smooth the rapid entry while preserving published contacts (61.35° → 2.21° peak shared-entry step at 120 Hz); broader choreography still needs review. Dance-double now has automatic three-second rolling contact planning and actual-judge replay; 12 automatic/mirrored studies pass native and headless WASM pose checks, with existing-layout plans/publications bit-identical. The 18-tile renderer and dance-double gameplay are implemented (2026-11-08), including preload/restart, Options preview, contact lights/presses/spill and geometry-aware framing; native off-screen GPU and headless WebGPU/WebGL2 checks pass. Pump half-double and double now also use this gameplay path (2026-11-08), with scored centers, bounded side escapes, reachable lift returns and 32 native/WASM motion cases. Eight prior layouts' plans and 584 rolling publications remain bit-identical. DanOni 9A now has per-contact Oni center selection, logical contact aggregation,
  both-center hazards and unscored-corner escapes with unchanged timing/model
  bounds. The 2026-11-08 full audit is complete: 11,675 passes / 66 contact
  failures / 70 Double pose failures / 55 pose CPU timeouts / 234 unsupported
  unplayable layouts; zero contact/wall timeouts, fatal deadlines or settling
  warnings. All 7,776 former passes remain passes. Five passing records have
  nonfatal guide warnings; see the gameplay plan for source coverage and evidence.
  The initial targeted Double pose-repair rerun had 67 full passes and three
  later baseline contact rejections. Mine-to-head/staggered-clearance follow-up
  now passes all 70 records with no failures, timeouts or settling warnings;
  126 native tests, the 79-category gate and ten headless WASM motion cases pass.
  The original 66-contact rerun had 43 passes and 23 rejections. Lift/support
  repairs then passed the four RUDE! versions and Silent Hill; rerunning the 18
  unresolved records now gives six more passes and 12 contact rejections, with
  zero pose failures, timeouts or warnings. Timed mine arrival/departure repair
  then passes five affected records (1116, 人マニア and 混乱少女 Single/Double),
  preserving 14 control contact plans; 132 native tests and all 79 category
  expectations pass. The subsequent full rerun (2026-11-09) gives **11,791
  passes / 9 contact rejections / 0 pose failures / 66 pose CPU timeouts / 234
  unsupported records / 0 settling warnings**, with two nonfatal guide warnings.
  All 70 former pose failures and 61 former contacts pass. A subsequent generic
  guarded-departure validation fix clears the four new G-SYMPHONiCORE Single
  regressions: 35/35 targeted charts, 133 native tests and all 79 category
  expectations pass; 31 control contact plans and the affected checked prefixes
  remain identical. The full audit was not rerun; its twelve new CPU timeouts
  remain follow-ups. Published model/contact limits are unchanged. The gameplay
  plan records coverage, independent review and the four-row RUDE! inspector
  lift-count metadata erratum; private inputs and tools remain uncommitted.
  Staggered-landing follow-up then clears KEEP ON MOVIN' Double, Megalovania
  Single (SM/SSC) and converted UNIQUE (SM/SSC): **41/41 targeted charts**, 136
  native tests and all 79 category expectations pass. A final gated recovery tier
  reserves scored companion landings; a narrow, source-proven post-mine approach
  handles near-coincident timing. All 36 control contact plans and five affected
  checked prefixes remain identical. Contact/model bounds and the 450 ms outward
  limit are unchanged; no full audit was rerun. The synthetic empty-tail
  deadline was traced to the harness using note completion as motion completion;
  gameplay already handles that correctly. Corrected full-tail tests cover both
  mirrors at 4/60 Hz, with 137 native tests passing and no production changes.
  Prepared as one unsigned gameplay update atop local `main` `9b67a48d`, keeping
  its refactored APIs and shared supported-layout list. Consolidation passes
  1,208 native tests (two existing ignored), strict clippy, full-app WASM check
  and the off-screen consecutive-play desktop lifecycle test. No new full audit.


- [Video backgrounds](video-backgrounds.md) (2026-10-09): done on the web,
  steps 1–9. Movies through WebCodecs or the FFmpeg wasm module in a
  worker; desktop's in `native-video.md`. Settings' movie tiles play a
  movie made in code until a bundled song has one (the maintainer,
  2026-12-03).
- [Overlays](overlays.md) (2026-10-14): done: DanOni's back and mask
  layers, `#BGCHANGES2` (decision 48), StepMania's named background
  effects and transitions (2026-10-21); the field filter drawn only
  over a background (2026-10-24). Scripted backgrounds and
  `#FGCHANGES` in their own plan.
- [Scripted backgrounds and `#FGCHANGES`](scripted-backgrounds.md)
  (2026-10-21): first slice done (folders with a `default.lua`, behind
  the field and as foregrounds, on the skins' sandboxed Lua host);
  StepMania 3.9's and ITG's formats drawn natively, render targets
  (2026-10-22); their movies since 2026-11-03 (`phase-8-gaps.md`, steps
  2 and 3). StepMania 3.9's formats' movie layers still draw nothing.
- [Phase 8's last gaps](phase-8-gaps.md) (2026-11-03): in progress, steps
  1 (random movies), 2 (a movie as an effect's second file) and 3 (a
  script's movie sprite) done 2026-11-03; step 4's study
  (`tools/background-design/`) chosen from and step 5 (generative
  backgrounds in play: four looks, the player's choice) done 2026-11-05;
  step 6 (documentation) left. Movies
  wherever StepMania 5.1 plays them (random movies for songs without
  changes and `-random-`, an effect's second file, a script's sprite),
  then generative backgrounds of our own, driven by the music alone, on
  by default in place of a missing song background (never for a
  Dancing☆Onigiri work) and optionally over a picture, the
  visualizations chosen from a round of experiments. Since 2026-12-05
  the dusk sky, the game's own background, is their default and Off is
  gone (`ui-levels.md`, section 40; PLAN.md decision 126).
- [OS and native video decoding on desktop](native-video.md) (2026-10-17):
  in progress. Done: VideoToolbox for checked H.264/HEVC/VP9, opt-in Metal
  planes, the sandboxed FFmpeg helper (decision 54); its FFmpeg messages
  written as their formats alone (round FU, 2026-12-11). Left: Media
  Foundation and the helper on Windows hardware, Linux VA-API, wider
  stream classes.

## UI and desktop

- [Logging](logging.md) (2026-12-07): round LG-1 done (decision 119):
  `crates/log` (`tracing` with a subscriber of our own, the filter,
  writers for stderr, the console, a ring, desktop's file and the tests'
  capture), both shells installing it first, desktop's start timeline on
  its spans, desktop's log file in the cache folder's `logs/` for the
  player's window run, `DDI_LOG`, the web's `log=` with spans on the
  Performance panel, and the experimental settings' level and file; one
  area a shell moved onto it. Round DL (2026-12-08): the shells' own
  lines records by area, devices named (decision 131), stderr colored on
  a terminal. Round LP (2026-12-09): a play's load, start and end as
  records on both shells. Rounds LG2, LG3, S6C and LW (2026-12-10): the
  web's console by level, imported things by no name, rooms and imports
  as records, the file as JSON lines on a switch, and every value a
  record writes through a `said` function, held by a census test. Round
  QL (2026-12-11, decision 132): a player's terminal quiet: what
  happens during a run a `debug` record, printed by no run (`DDI_LOG`
  shows it); the snapshot at quit printed by the runs that measure or
  test alone; the library's routine findings at `info`; Symphonia's tag
  warnings quiet. Next, in the maintainer's order: the web's error
  reports fed from `error` records, spans over a room's stage.
- [Localization](localization.md) (2026-11-07): steps 1 to 5 done (the
  groundwork; Noto Sans CJK JP's cuts on both shells, the font stack by
  language, Unicode line breaking; every screen's text a message, and
  what the rest of the game reports values the screens word; the edges:
  the web's loader and plain pages, desktop's app menu and dialogs, the
  packages' entries, the release's gate; a Japanese draft awaiting
  review, shipped since 2026-11-17: a Japanese system gets it; reviewed
  by agents, the last unverified messages in round JA, 2026-11-22, those
  changed since unverified again (165 on 2026-12-11), none by a person
  yet; each shipped language named in every other since round PX-L). The UI in
  Japanese as well as English, more languages later: Fluent messages
  with typed functions, every text a message or marked data (a
  pseudo-language test over every screen), every maintained language
  written with each change and unverified until a review is recorded
  against its hashes, a coverage check before releases; Noto Sans CJK JP
  and Unicode line breaking for Japanese.
- [System errors as values](system-errors.md) (2026-11-08): planned, not
  started; put aside by the maintainer on 2026-11-18. A
  system's failure carried with its kind (an `io::ErrorKind`, a
  DOMException's name, an HTTP status) instead of as text the screens
  guess the kind from again; the text guess kept for stored records.
- [Controller hints and reachability](controller-hints.md) (2026-10-27):
  implemented: automatic Xbox, PlayStation and Nintendo hints, generic fallback,
  per-controller artwork overrides and LB/LT/RT/RB primary Dance Single defaults;
  saved bindings remain intact. Physical hardware coverage is still unverified.
  Earlier reachability fixes include:
  More actions, shoulder navigation, results focus, binding capture and editor
  controls. Free-text typing is exempt; numeric editing is controller-operable.
  No virtual keyboard; dance-pad hint profiles deferred; browser/OS boundaries
  tracked separately. [Audit](../research/controller-reachability.md).
- [Touch controls](touch-controls.md) (2026-11-20): built, the look and
  the default open. Buttons under the thumbs at the bottom corners (up
  to seven lanes, 44 px and wider) or the dance mat's 3×3 pad (two for
  the doubles), drawn translucent over the unchanged field while touch
  is the input source, a slide changing lane only well inside the next
  target; the option in Settings and on the prompt, the prompt's diagram
  showing each receptor's control, both shells (desktop's untried on a
  real touch screen); the old full-height columns kept as a legacy
  choice. Three looks to choose from; Buttons by default changes what
  every touch player has. Round TC2 (2026-11-21): the glyphs are the
  start menu's rain outlines, one shape each (the prompt's diagram
  too); on an upright screen the dancing hand stands clear of the
  controls, the judgment and the combo; nothing of the page is
  selected during a play. Round DE (2026-11-22): under Reverse on an
  upright screen the receptors stand above the controls; a size option
  (Smaller, Standard, Larger) in Options and on the prompt. Round PU
  (2026-11-24): which pointer holds what during a play is one
  bookkeeping for both shells (`ddi_shell::play_pointers`), the web's
  rules where the two copies differed. Round PC (2026-12-05): the quit
  button and the volume in the top-left corner, kept clear of the
  field's band.
- [Controller input in the UI core](controller-input-core.md) (2026-10-30):
  done. The `Ui` owns the bindings, the connected pads and the hint
  source, takes pads' edges as they are and releases what each held
  control pressed; no thread-local, no revision polling, no settings side
  effect.
- [The start prompt, loading in the background](start-prompt.md)
  (2026-10-24): done (decision 61). Start never waits for the noteskin
  or the rest (a loading screen after an early Start), the countdown to
  Start on song select's plays, this play's options on the prompt (Speed,
  Reverse, Turn, Appearance, Lane cover, the noteskin; Save as default).
  Controls preview added 2026-10-27: the chart's receptors and primary
  bindings above the modifiers, a brief looping press demo, with auto-start
  taking priority. The music's volume in the card's corner, saying when
  the music is muted, since 2026-11-19 (round AB); worded as every
  sound's ("Sound is muted"), and on calibration's sound tests' cards too
  (round AD). The play's options open the same choosers as Settings'
  rows (round CH5, 2026-11-30); a watched stage's prompt says Watching
  from its first frame and keeps its volume (2026-12-10); the results'
  Retry, which counts down as song select's Start does, reads Again
  since round RB (2026-12-10).
- [Start menu and returning between screens](start-menu.md) (2026-10-20):
  implemented 2026-10-21. Singleplayer entry, a future Multiplayer hint (the
  multiplayer home since 2026-11-14; the two read Freeplay and Battle
  since 2026-12-01), caller-relative Options (Settings since
  2026-12-01), silent return from song select and desktop Quit. Animated Dosis
  wordmark added 2026-10-25 (Vivid outlines, reduced-motion still).
- [Our own UI core](ui-core.md) (2026-10-15): done 2026-10-16 (step 7
  through `desktop.md`). Later: StepMania themes, accessibility.
- [Our theme, first version](theme.md) (2026-10-15): done, refined since.
  The Infinito look; one header on every screen, a Back button and the
  live wordmark beside the screen's name; the menus' parts moving in from
  their edges, screens following each other on both shells (2026-10-26).
  Original OEM-inspired shortcut caps were added the same day, with retained
  A1/A2 charcoal SVG alternatives and pressed 3D references.
  The play HUD study was accepted 2026-10-29, retaining Iosevka; its
  shared renderer port is tracked in [Play HUD](play-hud.md). The
  results: the grade revealed on a counter's wheel (round AN,
  2026-11-28, to tune), a stage's standings moving to the match's new
  order (round SR, 2026-12-05, to tune), buttons that say what happens
  next (round RB, 2026-12-10, PLAN.md decision 128).
- [Desktop parity](desktop.md) (2026-10-16): in progress. Steps 7.0–7.9
  done; scripted backgrounds readied off the event loop (2026-10-22).
  Late pacing falls back to blocking where it keeps missing (fullscreen,
  measured, simulated and rerun 2026-10-22: late·1 falls back, late·2
  halves its misses without); a whole fullscreen song of late·2 fell back
  on a fullscreen transition's stall, which no longer counts; left: that
  run again, Windows (a hardware run, the helper's build). One app a data
  folder (2026-11-12): the app takes an OS file lock on its configuration
  folder and a second one does not start; the command-line utilities
  take none and write no settings; left: the dialog seen by a person,
  Windows and Linux run. The window as it was left (2026-11-28): size,
  place, maximized and fullscreen kept and checked against the displays
  at start; fullscreen borderless everywhere, no exclusive choice
  offered; left: the maintainer's run by hand, Windows and Linux run,
  macOS's in-place fullscreen measured. The cache folder kept to the
  experimental settings' Cache size (2026-11-28, round CC: least
  recently used first, never what is in use). The app's opening (round
  DS-A, 2026-12-03 and 12-04, PLAN.md decision 127): a loader as the
  web's, the window on the theme's ground from its first pixel, the
  fonts, the history and the sound device read off the window's thread,
  the importer's catalog after the reveal; fullscreen asked for before
  the window is first shown on macOS (phase 3); the settings' skin and
  a play's view readied under the loader (phase 4); the web's loader
  decided by the same rule since 2026-12-10 (`ddi_ui::loader`). Left:
  the loader drawn from a thread of its own (wgpu's Metal acquire asks
  AppKit from the calling thread), the maintainer's run with the
  importer, Windows and Linux run.
- [Packaging and releases](packaging.md) (2026-10-21): done; the release
  workflow's first run waits for a tag, and the first release is on
  hold (the maintainer, 2026-11-25). An ad hoc signed `.app` (zip,
  `.dmg`), a Linux tarball and a Windows zip, built for draft releases
  from tags; window icons, the Windows executable's icon and version, the
  console for flagged runs. Left: notarization, Intel Macs, Windows'
  video helper, the Windows parts checked on Windows, and the Linux
  package's glibc baseline, which moved with `ubuntu-latest` to 26.04's
  and which the package check does not hold (a decision for when the
  release comes off hold).
- [UI core mechanics](ui-core-mechanics.md) (2026-10-30): done 2026-10-30.
  Screens told when another screen covers or uncovers them (dialogs do
  not), replacing desktop's layer-name checks; every screen taking input
  while it enters, the prompt's fade an ordinary entrance; hover picked
  again only when something changed; the web's history state written
  only when it changes.
- [Basic and Advanced, the settings' hierarchy and a hidden settings
  screen](ui-levels.md) (2026-11-26): built (PLAN.md decisions 123, 124
  and 130), items 3, 7 and 8 of PLAN.md's "What comes next". Stages 1 to
  4 (2026-11-26 to 2026-11-28): the level, Basic by default, its switch
  "Show advanced settings", Basic hiding Advanced rows and counting
  those changed with Reset and Show; one message with two wordings (a
  Fluent `.advanced` attribute); Options regrouped from one table; the
  experimental settings screen (`#/experimental`, `--screen
  experimental`), found again once opened. Stage 5 and rounds CH3 to CH5
  (2026-11-29 and 30): a row's choices side by side in a chooser over
  Settings, stills of the field preview and live tiles, the start
  prompt's rows opening the same choosers, one copy of a skin's textures
  a device. Rounds ST1 to ST5 (2026-12-01): the screen called Settings,
  a home with a find field and seven sections (Gameplay, Look, Sound,
  Controls, Songs, Battle, General) in groups, Ctrl+Comma and the Mac's
  Settings…; a section's settings as cards in bands and a Preview key; a
  room's rules and settings as This room and Battle → When you host; a
  dial for every number, two drawn sides for an On/Off row, an Explained
  chooser for a rule that needs a sentence. Rounds PX-A to PX-M, TL, LR,
  PN and BP (2026-12-01 to 2026-12-09): the pictures drawn by the game
  (the field and a play's scenes in the player's skin, the dancing hand,
  Battle's stages, the room's own screens, the sounds heard and shown,
  the controller, Twitch's Glitch on Twitch access), the dusk sky behind
  them and in play (round SK, 2026-12-05, decision 126), every row
  walked in every state by the gallery export. Rounds PL, PA2 and PA3
  (2026-12-09 and 12-10): Settings' pictures kept by what they show
  and drawn ahead on any screen waiting on the player, never in
  gameplay, its skin let go once drawn. Open: a simplified performance
  selector, to design first (the maintainer, 2026-11-27); questions 3 to
  8 and 10 to 16 of its section 8 built as recommended without the
  maintainer's answer.
- [The credits revamp](credits.md) (2026-12-11, its screen redesigned
  2026-12-12): a design the maintainer decided on 2026-12-12, its stage
  0 built (round CR0) and stages 1 to 3 (round CR1: the data, the roll
  and its pop-ups; stage 4's pictures left), fixed after his first test
  (round CR1b, 2026-12-13: the roll compiled in, the details checked by
  its key, moving at once from the start menu's title, an eased end),
  and after his second look (round CR1d, 2026-12-13: no licence's name
  on the roll, no band, "Special thanks" from `credits/thanks.toml`,
  the thank-you line in the logo's Dosis):
  today's credits measured, what each licence in use
  obliges and which entries are courtesy, the entries in three tiers
  (those directly involved, those indirectly, the tools, libraries and
  asset bases), what a model made or helped make from the repository's
  records, and the screen as the maintainer chose it: a roll over the
  menu's rain that can be scrolled by hand and ends on "Thank you for
  playing!", its header, footer and scrollbar hidden until there is
  activity, each entry opening a detail view over the paused roll with
  one level further inside it (a pop-up); stages; its section 2 lists what was wrong or missing in
  the credits (the OFL's text not shipped with the web's fonts, the
  songs' chart licence links, the MPL libraries' source), fixed in
  stage 0.
- [What only tests use, in the builds players get](test-only-code.md)
  (2026-12-12): a survey and a proposal, nothing built (round TO). What
  ships today that only tests, tools and development reach (desktop's
  developer, widget and sample screens, testing flags and variables and
  bots; the web's four test routes, fake rooms, scripted chat, testing
  parameters and `window` switches), the web's measured savings (the
  test routes and fakes together 648 KB raw, 169 KB brotli, 3.8% of the
  app's module) and the desktop's estimated ones, who would break, a
  Cargo feature off by default on the two shells proposed, five tiers
  and six questions for the maintainer.
- [Shell sharing](shell-sharing.md) (2026-10-30): done. One field
  preview skin state in `ddi_shell` for both shells; skin loads sharing
  their drawings and parsed components, one load of a skin at a time, so
  the web's play stops polling and sleeping before its skin; the prompt's
  info and filter band built once; one owner of the web canvas's pointer.

## Library and import

- [Desktop DanOni URL importer](danoni-importer.md) (2026-10-19*): done; on
  by default for desktop since 2026-10-21 (never for the web or Windows);
  the build, package and integrity contract of the native helper; its
  build cache pruned to the four bundles used most recently and 24 GiB
  (2026-11-28 and 30). Left (decision 51): Windows confinement,
  managed-store durability, browser URL acquisition.
- [Shared songs by link](shared-songs.md) (2026-10-29): built (steps 1
  to 5: the shared song select, the hidden uploader, the Worker in the
  private server, movies streamed, desktop's too), and the way every
  online room's songs reach its members since M5d (2026-11-10). A
  short link loads a song or a pack from a private Cloudflare Worker to
  play without entering the library, with an expiry; a hidden,
  token-authenticated uploader in the app; the contract both repositories
  keep (one crate since 2026-11-10, `crates/share-protocol`), and online
  rooms' shares made under a room's upload grant (M5d). A link that
  never expires is an administrator's alone, offered only to them
  (2026-11-26 and 27).
- [Song sources: native plugins](source-plugins.md) (2026-11-25,
  revised 2026-11-26): stages 1 to 4 built, desktop only (PLAN.md
  decision 122); no plugin for a real site exists. Stage 1 (2026-11-26):
  the protocol (`crates/source-protocol`, version 1, with test vectors),
  the host (`crates/source-host`: plugins found in the data folder's
  `plugins/`, off until switched on, each a process of its own held to
  the protocol's limits and timeouts, off for the run after three
  abnormal ends; fetched songs in memory, the cache folder's `sources/`
  where memory will not do), `--source-check`, the SDK's start
  (`tools/source-sdk`) and synthetic test plugins
  (`tools/source-test-plugins`). Stage 2 (2026-11-26, the first a player
  can try, `--sources on`, tentative): "This computer" built in behind a
  switch of its own; Find songs from song select's More; a found song
  played without importing it, or imported. Stage 3 (2026-11-26): a found
  song added to an online room without importing it (the room's More,
  "Find songs to add…"; My songs' "Fetched this session"), no room model
  change. Round RC (2026-11-27): one ordered level says how far a
  source's song may go (played here only, added to rooms too, or
  imported as well), everything where a source says nothing, an item
  lowering it, never raising it. Round PH (2026-11-27): every play of a
  found song kept with where it came from, the songs played before from
  each source in Find songs, This computer's Import in place. Stage 4
  (2026-11-28): the plugins' rows at the Advanced level (since round
  ST1, 2026-12-01, a group of Settings → Songs' "Where songs come
  from"), each installed plugin with what it does and its digest,
  switched on after one question. The code review's fixes (round RP,
  2026-11-30), an imported item in a folder of its own with every file
  its songs name (round RS, 2026-11-30), and exactly the program hashed
  started (round SF, 2026-12-01). Decided: trusted native programs an
  advanced player installs, with no sandbox or network imposed by the
  game; the game ships none (the DanOni importer stays shipped for now);
  a separate process; memory first; the SDK here until the interface
  settles. Open: each site's terms and pacing, and what a site's songs
  may go into a room.
- [Quiet calibration](quiet-calibration.md) (2026-10-29): done
  (decision 76), the thresholds to tune by playing. The
  device banners, the devices line, the prompt's new-device step and the
  calibration outcome card go; new devices get the defaults silently; one
  muted line on the prompt suggests calibrating, kept or dropped by what
  the play history shows of the timing on the current devices.
- [Desktop DanOni URL imports](danoni-import.md) (2026-10-19*): the
  app/helper protocol, storage and verification as first planned; where it
  differs (the offline switch, the origin prompt), `danoni-importer.md` is
  current.
