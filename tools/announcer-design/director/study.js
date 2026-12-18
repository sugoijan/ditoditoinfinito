// The announcer director's study page. Draws what the wasm core decides;
// decides nothing itself. A development tool, English only, never shipped.
import { load, compact } from "./core.js";
import { renderGraph, renderMachine, powers, CLASSES } from "./graph.js";

const ROOT = "../../../";
const WASM = ROOT + "target/wasm32-unknown-unknown/release/ddi_director_study.wasm";
const BUILTIN = ROOT + "target/announcer-director/builtin.json";
// A provisional take's file, before its path under the provisional base.
const PROVISIONAL = "provisional:";
// A provisional line not made yet: lengths assumed, as the scenarios'.
const ASSUMED = { length: 1.6, voiced: 1.0 };
const FAMILY_ORDER = ["combo_broken", "life_lost", "remarks", "attack_incoming", "retort"];

const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const clone = (v) => JSON.parse(JSON.stringify(v));
const fmt = (t) => (t == null || !isFinite(t) ? "no limit" : t.toFixed(2));

const S = {
  core: null,
  defaults: null,
  index: [],
  presets: {},
  scenarioId: null,
  scenario: null,
  packs: [],
  packId: null,
  rules: [null, null],
  compare: false,
  editing: 0,
  out: [null, null],
  view: { from: 0, to: 10 },
  cursor: 0,
  selected: null, // { set, entry } or { happening }
  graphPlay: null,
  branch: null,
  audio: null,
  said: {}, // a built-in sound's path to what it says
  provisional: null, // the English voice's provisional lines (round AV3)
  sheetId: null, // the sheet shown on the Lines tab
  sheetCache: null,
  everything: false, // the Rules tab's "Everything" open
};
window.__study = S;

// ---------------------------------------------------------------- loading

async function init() {
  const status = $("status");
  try {
    status.textContent = "Loading the core…";
    const bytes = await (await fetch(WASM)).arrayBuffer();
    S.wasmBytes = bytes.byteLength;
    S.core = await load(bytes);
    S.defaults = S.core.defaults();
    S.rules = [clone(S.defaults.rules), clone(S.defaults.rules)];
    S.index = await (await fetch("scenarios/index.json")).json();
    for (const { id } of S.index) S.presets[id] = await (await fetch(`scenarios/${id}.json`)).json();
    await loadBuiltin();
  } catch (e) {
    status.innerHTML = `<span class="missing">Could not load: ${esc(e.message)}.</span> Build the core and the pack first (tools/announcer-design/README.md).`;
    throw e;
  }
  setupControls();
  chooseScenario(S.index[0].id);
  status.textContent = `Core loaded (${(S.wasmBytes / 1024).toFixed(0)} KB of wasm). ${S.packs.length} packs.`;
  window.__studyReady = true;
}

async function loadBuiltin() {
  const res = await fetch(BUILTIN);
  if (!res.ok) throw new Error(`${BUILTIN}: ${res.status}`);
  const b = await res.json();
  const scan = b.scan.packs[0];
  S.said = b.said || {};
  S.provisional = b.provisional || null;
  const enc = (f) => f.split("/").map(encodeURIComponent).join("/");
  const provBase = ROOT + (S.provisional?.base || "").replace(/^\//, "");
  const url = (f) => (f.startsWith(PROVISIONAL) ? provBase + enc(f.slice(PROVISIONAL.length)) : ROOT + "assets/announcers/" + enc(f));
  for (const lang of Object.keys(scan.resolved)) {
    // The English voice's provisional lines (never bundled) stand in for
    // the draft's new moments, where the English voice speaks.
    const withProvisional = lang === "en" || lang === "mixed";
    addPack({
      id: `builtin-${lang}`,
      title: `Built-in (${scan.name}), ${lang === "mixed" ? "languages mixed" : lang}${withProvisional && S.provisional ? ", with the provisional English lines for the new moments" : ""}`,
      scan, lang, lengths: b.lengths, url, provisional: withProvisional,
    });
  }
  addPack({
    id: "stepmania",
    title: "A plain StepMania-layout pack (built-in en's sounds, StepMania's and Etterna's lines alone)",
    scan, lang: "en", lengths: b.lengths, url, stepmaniaOnly: true,
  });
}

function addPack(p) {
  const made = S.core.pack({
    name: p.title,
    lines: p.scan.resolved[p.lang] || {},
    lengths: p.lengths || {},
    stepmania_only: !!p.stepmaniaOnly,
    // A script's classes, senses and conditions (round S7a), as the game
    // carries them to its director.
    line_marks: p.scan.line_marks || {},
    take_marks: Object.fromEntries((p.scan.takes || [])
      .filter((t) => t.sense || t.when)
      .map((t) => [t.file, { sense: t.sense, when: t.when }])),
  });
  p.director = made.pack;
  p.assumed = made.assumed;
  if (p.provisional && S.provisional) {
    for (const l of S.provisional.lines) {
      if (p.director.lines.some((x) => x.id === l.line)) continue;
      p.director.lines.push({
        id: l.line,
        takes: l.takes.map((t) => ({
          ...(t.file ? { file: PROVISIONAL + t.file } : {}),
          // Not made yet: its length assumed, and said so.
          length: t.length ?? ASSUMED.length,
          voiced: t.voiced ?? ASSUMED.voiced,
        })),
      });
    }
  }
  const old = S.packs.findIndex((x) => x.id === p.id);
  if (old >= 0) S.packs[old] = p;
  else S.packs.push(p);
  fillPackSelect();
  return p;
}

function pack() {
  return S.packs.find((p) => p.id === S.packId) || S.packs[0];
}

// What a take of a line says, where known: a built-in sound's words
// (its voice's PROVENANCE.toml), or a provisional line's text.
function takeInfo(p, lineId, i) {
  const take = p.director.lines.find((l) => l.id === lineId)?.takes[i];
  if (!take) return null;
  const prov = p.provisional && S.provisional?.lines.find((l) => l.line === lineId);
  if (prov) {
    const t = prov.takes[i];
    return { take, text: t?.text, provisional: true, made: !!t?.file };
  }
  return { take, text: take.file ? S.said[take.file] : null, provisional: false, made: !!take.file };
}

function fillPackSelect() {
  const sel = $("pack");
  if (!sel) return;
  sel.innerHTML = S.packs.map((p) => `<option value="${esc(p.id)}">${esc(p.title)}</option>`).join("");
  sel.value = S.packId || S.packs[0]?.id;
}

// ---------------------------------------------------------------- running

function rerun() {
  const sets = S.compare ? [0, 1] : [0];
  S.out = [null, null];
  for (const i of sets) {
    S.out[i] = S.core.run({ rules: S.rules[i], pack: pack().director, scenario: S.scenario });
  }
  renderAll();
}

function chooseScenario(id) {
  S.scenarioId = id;
  S.scenario = clone(S.presets[id]);
  S.selected = null;
  S.view = { from: S.scenario.from, to: S.scenario.to };
  S.cursor = S.scenario.from;
  S.graphPlay = S.scenario.place;
  $("scenario").value = id;
  rerun();
}

// ---------------------------------------------------------------- controls

function setupControls() {
  const sel = $("scenario");
  const groups = [["Worked cases of the draft", (s) => s.draft], ["More, to stress it", (s) => !s.draft]];
  sel.innerHTML = groups
    .map(([label, f]) => `<optgroup label="${esc(label)}">${S.index.filter(f).map((s) => `<option value="${s.id}">${esc(s.title)}</option>`).join("")}</optgroup>`)
    .join("");
  sel.onchange = () => chooseScenario(sel.value);
  S.packId = S.packs[0].id;
  fillPackSelect();
  $("pack").onchange = (e) => { S.packId = e.target.value; rerun(); };
  $("compare").onchange = (e) => {
    S.compare = e.target.checked;
    if (S.compare && !S.rulesBTouched) S.rules[1] = clone(S.rules[0]);
    if (!S.compare) S.editing = 0;
    rerun();
  };
  $("folder").onchange = (e) => readFolder([...e.target.files]);
  $("play").onclick = play;
  $("volume").oninput = (e) => { if (S.audio) S.audio.master.gain.value = +e.target.value; };
  $("theme").onclick = () => {
    const light = document.documentElement.classList.toggle("light");
    $("theme").textContent = light ? "Dark" : "Light";
  };
  if (matchMedia("(prefers-color-scheme: light)").matches) {
    document.documentElement.classList.add("light");
    $("theme").textContent = "Dark";
  }
  $("fit").onclick = () => { S.view = { from: S.scenario.from, to: S.scenario.to }; renderTimelines(); };
  $("zoomin").onclick = () => zoom(0.5, S.cursor);
  $("zoomout").onclick = () => zoom(2, S.cursor);
  for (const b of document.querySelectorAll(".tabs button")) {
    b.onclick = () => {
      for (const o of document.querySelectorAll(".tabs button")) o.setAttribute("aria-selected", o === b);
      for (const t of document.querySelectorAll(".tab")) t.hidden = t.id !== b.dataset.tab;
    };
  }
  addEventListener("resize", () => renderTimelines());
}

function zoom(factor, around) {
  const { from, to } = S.view;
  const span = Math.max(0.2, Math.min(600, (to - from) * factor));
  const f = (around - from) / (to - from);
  S.view = { from: around - f * span, to: around - f * span + span };
  renderTimelines();
}

// ---------------------------------------------------------------- render

function renderAll() {
  renderTimelines();
  renderCursor();
  renderGraphTab();
  renderRules();
  renderLines();
  renderPackView();
  renderHappenings();
  renderChecks();
}

const kindOf = (id, set = 0) => S.rules[set].kinds.find((k) => k.id === id);

function happeningLabel(h) {
  switch (h.what) {
    case "hit": return `hit, combo ${h.combo}`;
    case "miss": return `miss, combo was ${h.combo}`;
    case "life_lost": return `life lost, ${h.left} left`;
    case "comment": return `comment ${h.which}`;
    case "evaluation": return `evaluation: ${h.state}`;
    case "spot_clean": return h.first ? "spot clean (first)" : "spot clean";
    case "spot_ahead": return `spot ahead, the spot at ${h.spot}`;
    case "life": return `life ${Math.round(h.life * 100)}%`;
    case "notes": return `notes to ${h.to}, every ${h.every} s`;
    case "opening": return h.which;
    case "play_end": return `end: ${h.outcome}`;
    case "battle": return h.event + (h.until != null ? ` (until ${h.until})` : "");
    case "results": return h.kind;
    case "results_open": return `results open: ${h.grade ?? "no grade"}${h.reveal && h.reveal !== "wheel" ? ` (${h.reveal.replace(/_/g, " ")})` : ""}${h.skip ? `, a ${h.skip.by || "key"} press ${h.skip.at} s in` : ""}${h.covered != null ? `, Settings opened over them ${h.covered} s in` : ""}${h.says?.length ? `; then ${h.says.map((x) => x.kind).join(", ")}` : ""}${h.facts ? `; the play came to ${h.facts.lamp.replace(/_/g, " ")}${h.facts.first_clear ? ", a first clear" : ""}${h.facts.new_record ? ", a new record" : ""}${h.facts.near_next ? ", the next letter near" : ""} (its end's and results' lines raised by O21, decided)` : ""}${h.facts?.marks?.length ? `; marks: ${h.facts.marks.map((m) => m.replace(/_/g, " ")).join(", ")}` : ""}${h.stage ? `; ${h.stage.event} once confirmed (${h.stage.confirmed} s in)` : ""}${h.standing ? `; ${["", "first", "second", "third"][h.standing.place] || `place ${h.standing.place}`}${h.standing.shared ? " (shared)" : ""} in the stage, ${h.standing.before ? `from place ${h.standing.before} ` : ""}to place ${h.standing.after}${h.standing.after_shared ? " (shared)" : ""} in the match${h.standing.final_stage ? " on its final stage" : h.standing.before ? "" : " on its first stage"}, confirmed ${h.standing.confirmed ?? 0} s in (the stage's lines, decided 2026-12-16)` : ""}`;
    case "select": return h.which;
    default: return h.what.replace(/_/g, " ");
  }
}

// Gain of a fade at fraction u of it (0 to 1), as the shape says.
export function fadeGain(shape, u) {
  u = Math.min(1, Math.max(0, u));
  if (shape === "equal_power") return Math.cos((u * Math.PI) / 2);
  // Falling 60 dB evenly in decibels, brought to silence at its end.
  if (shape === "exponential") return (Math.pow(10, -3 * u) - 0.001) / 0.999;
  return 1 - u;
}

function renderTimelines() {
  const host = $("timelines");
  if (!S.out[0]) return;
  const sets = S.compare ? [0, 1] : [0];
  host.innerHTML = sets
    .map((i) => `<div class="timeline" data-set="${i}"><h2>${S.compare ? `Rules ${"AB"[i]}` : "Timeline"}${changedCount(i) ? ` <span class="tag changed">${changedCount(i)} rules changed</span>` : ""}${S.out[i].assumed.length ? ` <span class="muted">assumed lines: ${esc(S.out[i].assumed.join(", "))}</span>` : ""}</h2>${timelineSvg(i)}</div>`)
    .join("");
  for (const el of host.querySelectorAll("svg")) wireTimeline(el);
}

const GUTTER = 130;

function timelineSvg(set) {
  const out = S.out[set];
  const run = out.run;
  const width = Math.max(640, $("timelines").clientWidth - 4);
  const plot = width - GUTTER - 10;
  const { from, to } = S.view;
  const x = (t) => GUTTER + ((t - from) / (to - from)) * plot;
  const parts = [];
  let y = 18;
  const lanes = [];
  const lane = (name, h) => { lanes.push({ name, y, h }); const top = y; y += h + 6; return top; };

  // Axis.
  const span = to - from;
  const step = [0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 20, 30, 60].find((s) => span / s <= 14) || 120;
  for (let t = Math.ceil(from / step) * step; t <= to + 1e-9; t += step) {
    parts.push(`<line class="grid" x1="${x(t)}" x2="${x(t)}" y1="12" y2="9999"/><text x="${x(t) + 2}" y="10">${+t.toFixed(2)}</text>`);
  }

  // Happenings.
  const hy = lane("happenings", 30);
  S.scenario.happenings.forEach((h, i) => {
    const sel = S.selected?.happening === i ? " selected" : "";
    const row = i % 2;
    if (h.what === "spot_ahead") parts.push(`<line class="reveal-natural" x1="${x(h.spot)}" x2="${x(h.spot)}" y1="${hy}" y2="${hy + 30}"><title>The trouble spot's first note at ${h.spot}: the warning raised at ${h.at} must have ended by then (O7)</title></line><text class="small reveal-label" x="${x(h.spot) + 3}" y="${hy + 28}">spot</text>`);
    parts.push(`<g class="happening" data-h="${i}"><line x1="${x(h.at)}" x2="${x(h.at)}" y1="${hy}" y2="${hy + 30}" stroke="var(--accent)" class="${sel}"/><rect x="${x(h.at) - 5}" y="${hy + row * 14}" width="10" height="12" rx="2" fill="var(--accent)" class="${sel}"/><title>${esc(happeningLabel(h))} at ${h.at}</title></g>`);
  });

  // Phases.
  const regions = [...new Set(out.phases.map((p) => p.region))];
  const py = lane("phases", Math.max(26, regions.length * 13));
  regions.forEach((r, ri) => {
    const ps = out.phases.filter((p) => p.region === r);
    ps.forEach((p, i) => {
      const end = ps[i + 1] ? ps[i + 1].at : Math.max(to, S.scenario.to);
      const hue = (p.phase.length * 47 + p.phase.charCodeAt(0) * 13) % 360;
      const yy = py + ri * 13;
      const lx = Math.max(x(p.at), GUTTER) + 3;
      parts.push(`<rect x="${x(p.at)}" y="${yy}" width="${Math.max(0, x(end) - x(p.at))}" height="12" fill="hsl(${hue} 45% 45% / 0.45)"><title>${esc(r)}: ${esc(p.phase)} from ${p.at}</title></rect>${x(end) - lx > p.phase.length * 6.6 + 4 ? `<text x="${lx}" y="${yy + 10}" class="small">${esc(p.phase)}</text>` : ""}`);
    });
  });

  // The life gauge (O12): its life, the danger line and the recovery's
  // line, what the comeback's rule found, and where notes are coming.
  if (out.gauge) {
    const g = out.gauge;
    const gh = 44;
    const gy = lane("life", gh);
    const ly = (l) => gy + gh - l * gh;
    const end = Math.max(to, S.scenario.to);
    for (const [a, b] of g.running) parts.push(`<rect x="${x(a)}" y="${gy}" width="${Math.max(0, x(b) - x(a))}" height="${gh}" fill="var(--accent)" opacity="0.07"><title>Notes coming ${a} to ${b}: the comeback's counts run</title></rect>`);
    if (g.gauge.danger != null) parts.push(`<line x1="${GUTTER}" x2="${width}" y1="${ly(g.gauge.danger)}" y2="${ly(g.gauge.danger)}" stroke="var(--urgent)" stroke-dasharray="3 3"><title>The danger line, ${Math.round(g.gauge.danger * 100)}%</title></line>`);
    parts.push(`<line x1="${GUTTER}" x2="${width}" y1="${ly(g.above)}" y2="${ly(g.above)}" stroke="var(--event)" stroke-dasharray="3 3"><title>The recovery's line, ${Math.round(g.above * 100)}%</title></line>`);
    const pts = [];
    g.life.forEach(([t, l], i) => {
      const next = g.life[i + 1] ? g.life[i + 1][0] : end;
      pts.push(`${x(t)},${ly(l)} ${x(next)},${ly(l)}`);
    });
    parts.push(`<polyline points="${pts.join(" ")}" fill="none" stroke="var(--text)" stroke-width="1.5"><title>Life</title></polyline>`);
    for (const t of g.near_fails) parts.push(`<line x1="${x(t)}" x2="${x(t)}" y1="${gy}" y2="${gy + gh}" stroke="var(--urgent)" stroke-width="2"><title>A near fail at ${t.toFixed(2)}</title></line><text class="small" x="${x(t) + 3}" y="${gy + 10}">near fail</text>`);
    for (const t of g.comebacks) parts.push(`<line x1="${x(t)}" x2="${x(t)}" y1="${gy}" y2="${gy + gh}" stroke="var(--event)" stroke-width="2"><title>The comeback at ${t.toFixed(2)}</title></line><text class="small" x="${x(t) + 3}" y="${gy + 10}">comeback</text>`);
  }

  // The results' reveal (round AV4): where the grade lands, and a press
  // that landed it early (or was swallowed).
  for (const [, rv] of out.reveals || []) {
    const lx = x(rv.landed);
    parts.push(`<line class="reveal-land" x1="${lx}" x2="${lx}" y1="${hy}" y2="${y + CLASSES.length * 14 + 60}"><title>The grade lands at ${rv.landed.toFixed(2)}: the results' line is told${rv.none_because ? ` (nothing revealed: ${esc(rv.none_because)})` : ""}${rv.skipped ? `; a press landed it, ${(rv.natural - rv.landed).toFixed(2)} s before it would have (D3)` : ""}${rv.covered != null ? `; Settings opened over the results at ${rv.covered.toFixed(2)}: nothing more is said there (D4)` : ""}${rv.reduced ? "; under reduced motion: the same waits, the wheel drawn still (D1)" : ""}</title></line><text class="small reveal-label" x="${lx + 3}" y="${py - 2}">grade lands${rv.skipped ? " (skipped)" : rv.natural != null && rv.landed < rv.natural ? " (covered)" : ""}${rv.reduced ? " (still)" : ""}</text>`);
    if (rv.covered != null && rv.covered > rv.landed) parts.push(`<line class="reveal-natural" x1="${x(rv.covered)}" x2="${x(rv.covered)}" y1="${py}" y2="${py + regions.length * 13}"><title>Settings opened over the results at ${rv.covered.toFixed(2)} (D4)</title></line><text class="small reveal-label" x="${x(rv.covered) + 3}" y="${py - 2}">Settings</text>`);
    if ((rv.skipped || rv.landed < (rv.natural ?? rv.landed)) && rv.natural != null) parts.push(`<line class="reveal-natural" x1="${x(rv.natural)}" x2="${x(rv.natural)}" y1="${py}" y2="${py + regions.length * 13}"><title>Without the press it would have landed at ${rv.natural.toFixed(2)}</title></line>`);
  }

  // Moments by class.
  const my = lane("moments", CLASSES.length * 14);
  const classLabels = CLASSES.map((c, i) => `<text class="lanelabel" x="${GUTTER - 10}" y="${my + i * 14 + 10}" text-anchor="end" style="fill:var(--${c})">${c}</text>`);
  const crowd = {};
  for (const e of run.trace) {
    const c = e.class || "event";
    const row = CLASSES.indexOf(c);
    const px = Math.round(x(e.at) / 5);
    const k = `${row}:${px}`;
    const n = (crowd[k] = (crowd[k] || 0) + 1) - 1;
    const cx = x(e.at) + (n % 3) * 5;
    const cy = my + row * 14 + 7 + (Math.floor(n / 3) % 2) * 3 - 1;
    const color = `var(--${c})`;
    const sel = S.selected?.set === set && S.selected.entry === e.id ? " selected" : "";
    const shape = {
      said: `<circle cx="${cx}" cy="${cy}" r="5" fill="${color}"/>`,
      waited_then_said: `<circle cx="${cx}" cy="${cy}" r="5" fill="${color}" stroke="var(--text)" stroke-width="1.5"/>`,
      said_then_cut: `<circle cx="${cx}" cy="${cy}" r="5" fill="${color}" stroke="var(--cut)" stroke-width="2"/>`,
      dropped: `<path d="M${cx - 4},${cy - 4}L${cx + 4},${cy + 4}M${cx + 4},${cy - 4}L${cx - 4},${cy + 4}" stroke="${color}" stroke-width="2.5"/>`,
      told: `<circle cx="${cx}" cy="${cy}" r="4" fill="none" stroke="${color}" stroke-width="1.5"/>`,
      noted: `<path d="M${cx},${cy - 4}L${cx + 4},${cy}L${cx},${cy + 4}L${cx - 4},${cy}Z" fill="none" stroke="${color}"/>`,
    }[e.fate];
    parts.push(`<g class="entry${sel}" data-entry="${e.id}">${sel ? `<circle cx="${cx}" cy="${cy}" r="8" fill="none" stroke="var(--sel)" stroke-width="2"/>` : ""}${shape}<rect x="${cx - 6}" y="${cy - 6}" width="12" height="12" fill="transparent"/><title>#${e.id} ${esc(e.kind)}: ${e.fate.replace(/_/g, " ")}</title></g>`);
  }

  // The voice: each sound's voiced part and tail; a cut drawn as its fade.
  const vy = lane("voice", 40);
  const fades = Object.fromEntries(run.commands.filter((c) => c.do === "fade").map((c) => [c.sound, c]));
  let k = 0;
  for (const c of run.commands.filter((c) => c.do === "start")) {
    const e = run.trace[c.entry];
    const color = `var(--${e.class || "event"})`;
    const top = vy + (k++ % 2) * 20;
    const f = fades[c.sound];
    const voicedEnd = f ? Math.min(c.voiced_end, f.at) : c.voiced_end;
    const soundEnd = f ? Math.min(c.sound_end, f.at + f.seconds) : c.sound_end;
    parts.push(`<rect x="${x(c.at)}" y="${top}" width="${Math.max(1, x(voicedEnd) - x(c.at))}" height="18" fill="${color}" opacity="0.85"><title>${esc(c.line)}: voiced ${fmt(c.at)} to ${fmt(c.voiced_end)}</title></rect>`);
    if (!f || f.at > c.voiced_end) {
      const tailEnd = f ? f.at : c.sound_end;
      parts.push(`<rect x="${x(c.voiced_end)}" y="${top}" width="${Math.max(0, x(tailEnd) - x(c.voiced_end))}" height="18" fill="${color}" opacity="0.3"><title>tail to ${fmt(c.sound_end)}</title></rect>`);
    }
    if (f) {
      // The fade as a slope, its top following the gain.
      const n = 12;
      const pts = [];
      for (let i = 0; i <= n; i++) {
        const t = f.at + (f.seconds * i) / n;
        pts.push(`${x(t)},${top + 18 - 18 * fadeGain(f.shape, i / n)}`);
      }
      pts.push(`${x(f.at + f.seconds)},${top + 18}`, `${x(f.at)},${top + 18}`);
      parts.push(`<polygon points="${pts.join(" ")}" fill="var(--cut)" opacity="0.8"><title>faded from ${fmt(f.at)} over ${(f.seconds * 1000).toFixed(0)} ms (${f.shape})</title></polygon>`);
    }
    const lx = Math.max(x(c.at), GUTTER) + 3;
    if (x(soundEnd) - lx > 50) parts.push(`<text x="${lx}" y="${top + 13}" style="fill:var(--bg)" class="small">${esc(c.line.replace(/^(gameplay|battle|evaluation|select music) /, ""))}</text>`);
  }

  // Waiting: each moment queued, until it started or was dropped; its deadline ticked.
  // A remark held back by the spacing (round S2d) waits here too, its reasons in its title.
  const waits = [];
  for (const e of run.trace) {
    const w = e.steps.find((s) => s.step === "waited" || s.step === "held");
    if (!w) continue;
    const end = e.steps.find((s) => s.step === "said" || s.step === "dropped");
    const held = e.steps.filter((s) => s.step === "held").map((s) => `held for the spacing's ${s.why.rule.replace(/_/g, " ")} until ${fmt(s.until)}`);
    waits.push({ e, from: w.at, to: end ? end.at : w.at, until: w.step === "waited" ? w.until : null, said: end?.step === "said", held });
  }
  const rows = [];
  for (const w of waits) {
    let r = rows.findIndex((end) => end <= w.from);
    if (r < 0) { r = rows.length; rows.push(0); }
    rows[r] = Math.max(w.to, w.until ?? w.to) + 0.01;
    w.row = r;
  }
  const wy = lane("waiting", Math.max(1, rows.length) * 10);
  for (const w of waits) {
    const top = wy + w.row * 10;
    parts.push(`<rect x="${x(w.from)}" y="${top + 2}" width="${Math.max(1, x(w.to) - x(w.from))}" height="6" fill="var(--${w.e.class})" opacity="${w.said ? 0.8 : 0.4}"><title>#${w.e.id} ${esc(w.e.kind)} waiting ${fmt(w.from)} to ${fmt(w.to)}${w.until != null ? `, worth saying until ${fmt(w.until)}` : ""}${w.held.length ? `; ${esc(w.held.join("; "))}` : ""}</title></rect>`);
    if (w.until != null) parts.push(`<line x1="${x(w.until)}" x2="${x(w.until)}" y1="${top}" y2="${top + 10}" stroke="var(--dropped)" stroke-width="2"/>`);
  }

  // Cooldowns: from each line said that starts its family's.
  const rules = S.rules[set];
  const cds = [];
  for (const e of run.trace) {
    const said = e.steps.find((s) => s.step === "said");
    if (!said) continue;
    const kind = rules.kinds.find((k) => k.id === e.kind);
    if (kind?.family && rules.cooldowns[kind.family] != null) cds.push({ family: kind.family, from: said.at, to: said.at + rules.cooldowns[kind.family] });
    if (kind?.tags?.includes("retort")) cds.push({ family: "retort", from: e.at, to: e.at + rules.retort.cooldown });
  }
  const fams = FAMILY_ORDER.filter((f) => cds.some((c) => c.family === f));
  const cy = lane("cooldowns", Math.max(1, fams.length) * 10);
  for (const c of cds) {
    const top = cy + fams.indexOf(c.family) * 10;
    parts.push(`<rect x="${x(c.from)}" y="${top + 2}" width="${Math.max(1, x(c.to) - x(c.from))}" height="6" fill="var(--muted)" opacity="0.5"><title>${esc(c.family)} cools down ${fmt(c.from)} to ${fmt(c.to)}</title></rect><text x="${x(c.from) + 2}" y="${top + 8}" class="small" style="font-size:8px">${esc(c.family)}</text>`);
  }

  parts.push(`<line class="cursor" x1="${x(S.cursor)}" x2="${x(S.cursor)}" y1="12" y2="${y}"/>`);
  const labels = lanes.map((l) => `<text class="lanelabel" x="4" y="${l.y + 11}" style="font-weight:600">${l.name}</text>`).join("");
  const clip = `clip-${set}`;
  return `<svg data-set="${set}" width="${width}" height="${y}" viewBox="0 0 ${width} ${y}"><defs><clipPath id="${clip}"><rect x="${GUTTER - 6}" y="0" width="${width - GUTTER + 6}" height="${y}"/></clipPath></defs>${labels}${classLabels.join("")}<g clip-path="url(#${clip})">${parts.join("")}</g></svg>`;
}

function wireTimeline(svg) {
  const set = +svg.dataset.set;
  const width = svg.viewBox.baseVal.width;
  const plot = width - GUTTER - 10;
  // A drag outlives the picture it started on (the timeline is drawn
  // again as the trace is remade), so it follows the window.
  const r0 = svg.getBoundingClientRect();
  const view0 = { ...S.view };
  const toTime = (clientX) => {
    const px = ((clientX - r0.left) / r0.width) * width;
    return view0.from + ((px - GUTTER) / plot) * (view0.to - view0.from);
  };
  const follow = (move, up) => {
    const m = (e) => move(e);
    const u = (e) => { removeEventListener("pointermove", m); removeEventListener("pointerup", u); up(e); };
    addEventListener("pointermove", m);
    addEventListener("pointerup", u);
  };
  svg.onpointerdown = (ev) => {
    ev.preventDefault();
    const h = ev.target.closest(".happening");
    const en = ev.target.closest(".entry");
    if (h) {
      const i = +h.dataset.h;
      S.selected = { happening: i };
      let pending = false;
      follow((m) => {
        S.scenario.happenings[i].at = Math.round(toTime(m.clientX) * 100) / 100;
        S.edited = true;
        if (!pending) {
          pending = true;
          requestAnimationFrame(() => { pending = false; rerun(); });
        }
      }, () => rerun());
      renderTimelines();
      renderHappenings();
      return;
    }
    if (en) {
      const e = S.out[set].run.trace[+en.dataset.entry];
      S.selected = { set, entry: e.id };
      S.cursor = e.at;
      renderAll();
      return;
    }
    const start = ev.clientX;
    let moved = false;
    follow((m) => {
      if (Math.abs(m.clientX - start) > 3) moved = true;
      if (!moved) return;
      const dt = ((m.clientX - start) / r0.width) * (width / plot) * (view0.to - view0.from);
      S.view = { from: view0.from - dt, to: view0.to - dt };
      renderTimelines();
    }, (u) => {
      if (moved) return;
      S.cursor = toTime(u.clientX);
      S.selected = null;
      renderTimelines();
      renderCursor();
      renderGraphTab();
    });
  };
  svg.addEventListener("wheel", (ev) => {
    ev.preventDefault();
    const r = svg.getBoundingClientRect();
    const px = ((ev.clientX - r.left) / r.width) * width;
    zoom(ev.deltaY > 0 ? 1.25 : 0.8, S.view.from + ((px - GUTTER) / plot) * (S.view.to - S.view.from));
  }, { passive: false });
}

// For the headless check and the console: show a stretch of time, and
// select a moment as a click on it does.
S.show = (from, to, cursor) => { S.view = { from, to }; if (cursor != null) S.cursor = cursor; renderAll(); };
S.select = (set, entry) => { const e = S.out[set].run.trace[entry]; S.selected = { set, entry }; S.cursor = e.at; renderAll(); };

// ---------------------------------------------------------------- cursor

// The director's state at time t: the last snapshot at or before it,
// read at t.
function stateAt(set, t) {
  const run = S.out[set].run;
  let st = null;
  for (const s of run.states) if (s.at <= t + 1e-9) st = s;
  return st;
}

function voiceAt(set, t) {
  const st = stateAt(set, t);
  const sp = st?.speaking;
  const fading = (st?.fading || []).filter((f) => f.until > t && f.from <= t);
  let mode = "quiet";
  if (sp && t >= sp.start && t < sp.sound_end) mode = t < sp.voiced_end ? "speaking" : "tail";
  return { st, sp, mode, fading };
}

function renderCursor() {
  const host = $("cursor");
  if (!S.out[0]) return;
  const sets = S.compare ? [0, 1] : [0];
  host.innerHTML = sets.map((set) => cursorCard(set)).join("") + entryCard();
}

function cursorCard(set) {
  const t = S.cursor;
  const { st, sp, mode, fading } = voiceAt(set, t);
  const waiting = (st?.waiting || []);
  const cds = (st?.cooldowns || []).filter((c) => c.until > t);
  const r = st?.retort;
  return `<div class="card"><h3>${S.compare ? `Rules ${"AB"[set]}: ` : ""}the director at ${t.toFixed(3)} s</h3>
  <div>Voice: <b>${mode}</b>${sp && mode !== "quiet" ? `, #${sp.entry} <span class="class-${sp.class}">${esc(sp.line)}</span> (${sp.class}, ${sp.sense.replace("_", " ")}), voiced to ${fmt(sp.voiced_end)}, sound to ${fmt(sp.sound_end)}` : ""}</div>
  ${fading.length ? `<div>Fading: ${fading.map((f) => `#${f.entry} ${esc(f.line)} until ${fmt(f.until)}`).join("; ")}</div>` : ""}
  <div>Waiting: ${waiting.length ? `<ul>${waiting.map((w) => `<li>#${w.entry} <span class="class-${w.class}">${esc(w.kind)}</span> until ${fmt(w.until)}${w.until != null ? ` (${(w.until - t).toFixed(2)} s left)` : ""}</li>`).join("")}</ul>` : "nothing"}</div>
  <div>Cooldowns: ${cds.length ? cds.map((c) => `${esc(c.family)} ${(c.until - t).toFixed(2)} s left`).join(", ") : "none running"}</div>
  <div>Retort: ${r ? `${r.used} of ${r.limit} used${r.last != null ? `, last at ${fmt(r.last)}` : ""}` : S.rules[set].retort.enabled ? `0 of ${S.rules[set].retort.per_play} used` : "off"}</div>
  ${renderMachine(mode, fading.length > 0, waiting.length)}
  </div>`;
}

function selectedEntry() {
  if (!S.selected || S.selected.entry == null) return null;
  return S.out[S.selected.set]?.run.trace[S.selected.entry] || null;
}

function entryCard() {
  const e = selectedEntry();
  if (!e) {
    // The moment nearest the cursor.
    return `<div class="card"><h3>Why</h3><p class="muted">Select a moment on the timeline to read the trace's own words for it.</p></div>`;
  }
  const said = e.steps.find((s) => s.step === "said");
  const p = pack();
  const take = said && e.line ? p.director.lines.find((l) => l.id === e.line)?.takes[said.take] : null;
  const info = said && e.line ? takeInfo(p, e.line, said.take) : null;
  return `<div class="card"><h3>Why: #${e.id} <span class="class-${e.class}">${esc(e.kind)}</span> <span class="fate-${e.fate}">${e.fate.replace(/_/g, " ")}</span></h3>
  <div class="small">${e.class || ""} · ${e.sense?.replace("_", " ") || ""} · line ${esc(e.line || "none")}${e.until != null ? ` · worth saying until ${fmt(e.until)}` : ""}${take?.file ? ` · take ${said.take + 1}: <code>${esc(take.file.replace(PROVISIONAL, ""))}</code>` : ""}${info?.text ? ` · "${esc(info.text)}"` : ""}${info?.provisional ? ` <span class="tag draft">provisional${info.made ? "" : ", not made yet"}</span>` : ""}</div>
  <ol class="words">${e.words.map((w) => `<li>${esc(w)}</li>`).join("")}</ol>
  <div class="small muted">Decided with: ${e.state.speaking ? `#${e.state.speaking.entry} ${esc(e.state.speaking.line)} speaking` : "the voice free"}; ${e.state.waiting.length} waiting; ${e.state.cooldowns.length} cooldowns.</div></div>`;
}

// ---------------------------------------------------------------- graph

function renderGraphTab() {
  if (!S.out[0]) return;
  const host = $("graph");
  const plays = S.defaults.plays;
  const play = plays.find((p) => p.place === S.graphPlay) || plays[0];
  const e = selectedEntry();
  const lit = { phases: new Set(), kind: null, take: null };
  const t = e ? e.at : S.cursor;
  if (play.place === S.scenario.place) {
    const out = S.out[S.selected?.set ?? 0];
    for (const region of new Set(out.phases.map((p) => p.region))) {
      let cur = null;
      for (const p of out.phases) if (p.region === region && p.at <= t + 1e-9) cur = p.phase;
      if (cur) lit.phases.add(cur);
    }
  }
  if (e) {
    lit.kind = e.kind;
    const said = e.steps.find((s) => s.step === "said");
    if (said) lit.take = { line: e.line, take: said.take };
  }
  host.innerHTML = `<div class="rule"><label>Type of play <select id="graphplay">${plays.map((p) => `<option value="${p.place}"${p === play ? " selected" : ""}>${esc(p.title)}</option>`).join("")}</select></label>
    <span class="muted">${esc(play.about)}</span></div>
    <p class="small muted">Laid out from the core's data: each type of play's phases and branches (<code>ddi_voice_director::plays</code>), the kinds' classes and senses, the cut table and the places (the rules ${S.compare ? "A" : ""} shown), and the chosen pack's pool. Dashed: proposed (the draft's, scripted here). Click a branch to list the scenarios' moments that took it.</p>
    <div class="graph-wrap">${renderGraph(play, S.rules[0], pack(), lit, S.defaults.lines)}</div>
    <div id="branchlist"></div>`;
  $("graphplay").onchange = (ev) => { S.graphPlay = ev.target.value; S.branch = null; renderGraphTab(); };
  for (const n of host.querySelectorAll(".graph-node[data-kind]")) {
    n.onclick = () => { S.branch = n.dataset.kind; listBranch(play); };
  }
  if (S.branch) listBranch(play);
}

// Every moment of the given kind, in every scenario of this type of play,
// with the rules A and the chosen pack.
function listBranch(play) {
  const rows = [];
  for (const { id } of S.index) {
    const sc = id === S.scenarioId ? S.scenario : S.presets[id];
    if (sc.place !== play.place) continue;
    const out = S.core.run({ rules: S.rules[0], pack: pack().director, scenario: sc });
    for (const e of out.run.trace) {
      if (e.kind !== S.branch) continue;
      let phase = null;
      for (const p of out.phases) if (p.region === "play" && p.at <= e.at + 1e-9) phase = p.phase;
      rows.push({ id, title: sc.title, e, phase });
    }
  }
  $("branchlist").innerHTML = `<h3>Moments of <code>${esc(S.branch)}</code> in the ${esc(play.title.toLowerCase())} scenarios</h3>${rows.length ? `<table><tr><th>Scenario</th><th>Moment</th><th>Phase</th><th>Fate</th><th>Line</th></tr>${rows.map((r) => `<tr><td><a href="#" data-go="${r.id}" data-entry="${r.e.id}">${esc(r.title)}</a></td><td>#${r.e.id} at ${fmt(r.e.at)}</td><td>${esc(r.phase || "")}</td><td class="fate-${r.e.fate}">${r.e.fate.replace(/_/g, " ")}</td><td>${esc(r.e.line || "")}</td></tr>`).join("")}</table>` : `<p class="muted">None of the scenarios raises it.</p>`}`;
  for (const a of $("branchlist").querySelectorAll("a[data-go]")) {
    a.onclick = (ev) => {
      ev.preventDefault();
      if (a.dataset.go !== S.scenarioId) chooseScenario(a.dataset.go);
      const e = S.out[0].run.trace[+a.dataset.entry];
      S.selected = { set: 0, entry: e.id };
      S.cursor = e.at;
      renderAll();
    };
  }
}

// ---------------------------------------------------------------- rules

const get = (obj, path) => path.reduce((o, k) => o?.[k], obj);
function set(obj, path, v) {
  const last = path[path.length - 1];
  get(obj, path.slice(0, -1))[last] = v;
}

function changedCount(i) {
  return diffPaths(S.rules[i], S.defaults.rules).length;
}

function diffPaths(a, b, path = []) {
  if (JSON.stringify(a) === JSON.stringify(b)) return [];
  if (typeof a !== "object" || a === null || typeof b !== "object" || b === null) return [path];
  const out = [];
  for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) out.push(...diffPaths(a[k], b[k], [...path, k]));
  return out;
}

function ruleRow(path, label, kind, opts = {}) {
  const r = S.rules[S.editing];
  const v = get(r, path);
  const d = get(S.defaults.rules, path);
  const changed = JSON.stringify(v) !== JSON.stringify(d);
  const id = "r-" + path.join("-");
  let input = "";
  const show = (x) => (x == null ? "none" : opts.ms ? `${Math.round(x * 1000)} ms` : typeof x === "boolean" ? (x ? "on" : "off") : String(x));
  if (kind === "bool") input = `<input type="checkbox" id="${id}"${v ? " checked" : ""}>`;
  else if (kind === "optnum") input = `<input type="number" id="${id}" value="${v ?? ""}" step="${opts.step ?? 1}" min="0" placeholder="no limit">`;
  else if (kind === "num") {
    const shown = opts.ms ? Math.round(v * 1000) : v;
    input = `<input type="number" id="${id}" value="${shown}" step="${opts.step ?? 0.1}" min="${opts.min ?? 0}" max="${opts.max ?? 9999}">${opts.range ? `<input type="range" id="${id}-r" value="${shown}" step="${opts.step ?? 1}" min="${opts.range[0]}" max="${opts.range[1]}">` : ""}${opts.ms ? " ms" : opts.unit ? " " + opts.unit : ""}`;
  } else if (kind === "select") input = `<select id="${id}">${opts.options.map((o) => `<option${o === v ? " selected" : ""}>${o}</option>`).join("")}</select>`;
  return `<div class="rule${changed ? " changed" : ""}" data-path="${esc(JSON.stringify(path))}" data-kind="${kind}" data-ms="${opts.ms ? 1 : 0}">
    ${opts.o ? `<span class="tag">${opts.o}</span>` : ""}<span class="name">${esc(label)}</span> ${input}
    <span class="rec">recommended: ${esc(show(d))}</span>${changed ? ` <span class="tag changed">changed</span> <button type="button" data-reset>Reset</button>` : ""}</div>`;
}

// What differs from the draft's recommendations, each with its reset:
// kept in view outside "Everything".
function changedList(r, d) {
  const paths = diffPaths(r, d);
  if (!paths.length) return `<p class="small muted">Every rule is at the draft's recommendation.</p>`;
  const name = (path) => (path[0] === "kinds" ? `kind ${get(r, ["kinds", path[1], "id"])}: ${path.slice(2).join(" ")}` : path.join(" ").replace(/_/g, " "));
  const show = (v) => (v === undefined ? "none" : JSON.stringify(v));
  return `<div class="card changedlist"><b>${paths.length} changed from the recommendations</b><ul>${paths.map((path) => `<li><span class="tag changed">changed</span> ${esc(name(path))}: ${esc(show(get(r, path)))} (recommended ${esc(show(get(d, path)))}) <button type="button" data-resetpath="${esc(JSON.stringify(path))}">Reset</button></li>`).join("")}</ul></div>`;
}

function choiceCard(c, r, d) {
  const v = get(r, c.path);
  const isB = JSON.stringify(v) === JSON.stringify(c.value);
  const isA = JSON.stringify(v) === JSON.stringify(get(d, c.path));
  const name = `choice-${c.id}-${S.editing}`;
  return `<div class="card choice${isA ? "" : " changed"}"><h4><span class="tag">${esc(c.id)}</span>${c.decided ? ` <span class="tag decided">${c.decided.startsWith("Assumed") ? "assumed" : "decided"}</span>` : ""} ${esc(c.question)}</h4>
    ${c.decided ? `<div class="small muted">${esc(c.decided)}</div>` : ""}
    <label><input type="radio" name="${name}" value="a" data-choice="${esc(c.id)}"${isA ? " checked" : ""}> A: ${esc(c.a)}</label>
    <label><input type="radio" name="${name}" value="b" data-choice="${esc(c.id)}"${isB ? " checked" : ""}> B: ${esc(c.b)}</label>
    ${!isA && !isB ? `<div class="small"><span class="tag changed">changed</span> set to neither answer under Everything: ${esc(JSON.stringify(v))}</div>` : !isA ? '<div class="small"><span class="tag changed">changed</span> from the recommendation</div>' : ""}
    <div><button type="button" data-showchoice="${esc(c.id)}">Show me: A against B</button> <span class="small muted">${esc(c.watch)}</span></div></div>`;
}

// A choice shown: its scenario, the rules as they are with this answer
// at A (recommended) and at B (changed), side by side.
function showChoice(c) {
  const a = clone(S.rules[0]);
  set(a, c.path, clone(get(S.defaults.rules, c.path)));
  const b = clone(a);
  set(b, c.path, clone(c.value));
  S.rules = [a, b];
  S.rulesBTouched = true;
  S.compare = true;
  $("compare").checked = true;
  chooseScenario(c.show);
  $("timelines").scrollIntoView({ block: "start" });
}
S.showChoice = (id) => showChoice(sheetsFor(S.rules[0]).choices.find((x) => x.id === id));

function renderRules() {
  const host = $("rules");
  const r = S.rules[S.editing];
  const d = S.defaults.rules;
  const cell = (row, col) => {
    const v = r.table[row][col];
    const changed = v !== d.table[row][col];
    return `<td${changed ? ' class="changed"' : ""}><select data-cell="${row},${col}">${["cut", "wait", "drop"].map((o) => `<option${o === v ? " selected" : ""}>${o}</option>`).join("")}</select>${changed ? ` <span class="tag changed">rec. ${d.table[row][col]}</span>` : ""}</td>`;
  };
  const fams = Object.keys(d.cooldowns);
  host.innerHTML = `
  <div class="rule">${S.compare ? `Editing <label><input type="radio" name="editing" value="0"${S.editing === 0 ? " checked" : ""}> rules A</label> <label><input type="radio" name="editing" value="1"${S.editing === 1 ? " checked" : ""}> rules B</label> <button type="button" id="copyab">Copy A to B</button>` : "Editing the rules (tick side by side above for a second set)."}
   <button type="button" id="resetall">Reset all to the draft's recommendations</button> <span class="muted">${changedCount(S.editing)} changed. Every value here is the maintainer's decision where he made one (D1 to D4 on 2026-12-14; O1 to O19 and O21 on 2026-12-15, O20 fallen away; the results' follow-ups on 2026-12-16), else the draft's recommendation; the comeback's numbers are his, to be tuned.</span></div>
  ${changedList(r, d)}
  <h3>The rules in plain words${S.compare ? ` (rules ${"AB"[S.editing]})` : ""}</h3>
  <div class="sentences">${sheetsFor(r).sentences.map((pg) => `<div class="card"><h4>${esc(pg.title)}</h4><ul>${pg.sentences.map((x) => `<li>${esc(x)}</li>`).join("")}</ul></div>`).join("")}</div>
  <p class="small muted">Made by the core from the rules being edited: change one below and these change with it.</p>
  <h3>The choices</h3>
  <p class="small muted">The draft's questions that change what the director does. Each is set to A: the draft's recommendation while it is open, the maintainer's answer where he decided it (marked decided), or what is assumed until he says (marked assumed). Show me opens a scenario where the two answers differ, A and B side by side.</p>
  <div class="choices">${sheetsFor(r).choices.map((c) => choiceCard(c, r, d)).join("")}</div>
  <details id="everything"${S.everything ? " open" : ""}><summary>Everything: the table of classes, every number, every kind and place</summary>
  <div class="rules-grid">
  <div><h3>Classes, and what a new moment does to the line speaking <span class="tag">O1</span></h3>
  <table><tr><th>New \\ Speaking</th>${CLASSES.map((c) => `<th class="class-${c}">${c}</th>`).join("")}</tr>
  ${CLASSES.map((row) => `<tr><th class="class-${row}">${row}</th>${CLASSES.map((col) => cell(row, col)).join("")}</tr>`).join("")}</table>
  <div class="rule">A strictly higher order cuts within: ${CLASSES.map((c) => `<label><input type="checkbox" data-hoc="${c}"${r.higher_order_cuts.includes(c) ? " checked" : ""}> ${c}</label>`).join(" ")}
   <span class="rec">recommended: ${d.higher_order_cuts.join(", ")}</span></div>
  </div>
  <div><h3>How a line ends (never a hard stop)</h3>
  ${ruleRow(["cut", "fade"], "A cut's fade", "num", { ms: true, step: 1, min: 5, max: 1000, range: [20, 200] })}
  ${ruleRow(["cut", "shape"], "Its shape", "select", { options: ["linear", "equal_power", "exponential"] })}
  ${ruleRow(["cut", "next_after"], "The next line starts after the fade's start", "num", { ms: true, step: 1, min: 0, max: 1000, range: [0, 300] })}
  <p class="small muted">0 ms: the next line over the whole fade; the fade's length: as it ends; more: a gap. The core never asks for a fade under ${Math.round(S.defaults.min_fade * 1000)} ms.</p>
  ${ruleRow(["stop", "fade"], "A quit's or restart's fade", "num", { ms: true, step: 1, min: 5, max: 1000, range: [20, 200] })}
  ${ruleRow(["stop", "shape"], "Its shape", "select", { options: ["linear", "equal_power", "exponential"] })}
  <p class="small muted">Today a quit or a restart calls <code>stop_all</code>: desktop's mixer fades every sound, the voice's too, over 5 ms; the web's <code>stop_all</code> stops each source at once, with no fade.</p>
  ${ruleRow(["speak_over_tail"], "The next line may start over a tail (voice-tail-v0)", "bool")}
  </div>
  <div><h3>Cooldowns, seconds from a line's start</h3>
  ${fams.map((f) => ruleRow(["cooldowns", f], f, "num", { step: 0.5, unit: "s" })).join("")}
  </div>
  <div><h3>The retort (C6)</h3>
  ${ruleRow(["retort", "enabled"], "The retort", "bool")}
  ${ruleRow(["retort", "cuts"], "It cuts the praise (off: follows its voiced end)", "bool", { o: "O4" })}
  ${ruleRow(["retort", "window"], "Its window after the praise's voiced end", "num", { o: "O5", step: 0.05, unit: "s" })}
  ${ruleRow(["retort", "heard"], "The part of the praise's voice heard before it cuts in (0 to 1)", "num", { step: 0.05 })}
  ${ruleRow(["retort", "cooldown"], "Seconds between two", "num", { step: 1, unit: "s" })}
  ${ruleRow(["retort", "per_play"], "At most a play", "num", { step: 1 })}
  ${ruleRow(["retort", "not_before"], "Never in a play's first", "num", { step: 1, unit: "s" })}
  ${ruleRow(["retort", "in_stage"], "In a stage, against the player's own praise", "bool")}
  </div>
  <div><h3>The comeback (O12, decided)</h3>
  ${ruleRow(["comeback", "enabled"], "The comeback", "bool", { o: "O12" })}
  ${ruleRow(["comeback", "near_fail"], "A near fail: seconds below the danger line in all", "num", { step: 0.5, unit: "s" })}
  ${ruleRow(["comeback", "within"], "within the last", "num", { step: 0.5, unit: "s" })}
  ${ruleRow(["comeback", "above"], "The recovery: life above (0 to 1)", "num", { step: 0.05 })}
  ${ruleRow(["comeback", "hold"], "held for", "num", { step: 0.5, unit: "s" })}
  ${ruleRow(["comeback", "break_after"], "A gap between notes longer than this stops the counts", "num", { step: 0.25, unit: "s" })}
  ${ruleRow(["comeback", "per_play"], "At most a play", "num", { step: 1 })}
  </div>
  <div><h3>How far apart the remarks come (round S2d, proposed, to tune by ear)</h3>
  ${ruleRow(["spacing", "start", "seconds"], "No remark before this long of notes (a break longer than the comeback's gap not counting)", "num", { step: 1, unit: "s" })}
  ${ruleRow(["spacing", "start", "notes"], "and this many notes judged", "num", { step: 1 })}
  ${ruleRow(["spacing", "start", "or_seconds"], "or this long of notes, whichever first", "num", { step: 1, unit: "s" })}
  ${ruleRow(["spacing", "after_line"], "No remark until this long after the last line's voice ended", "num", { step: 0.5, unit: "s" })}
  ${ruleRow(["spacing", "between"], "Between two remarks' starts", "num", { step: 1, unit: "s" })}
  ${ruleRow(["spacing", "between_changed"], "where the state changed (hot, good, danger)", "num", { step: 1, unit: "s" })}
  ${ruleRow(["spacing", "ahead"], "A remark's voice must end this long before a line expected", "num", { step: 0.5, unit: "s" })}
  ${ruleRow(["spacing", "late"], "A line expected looked at again this long after it was due", "num", { step: 0.25, unit: "s" })}
  ${ruleRow(["spacing", "danger", "start", "seconds"], "Danger: none before this long of notes", "num", { step: 1, unit: "s" })}
  ${ruleRow(["spacing", "danger", "start", "notes"], "and this many notes", "num", { step: 1 })}
  ${ruleRow(["spacing", "danger", "start", "or_seconds"], "or this long of notes, whichever first", "num", { step: 1, unit: "s" })}
  ${ruleRow(["spacing", "danger", "after_line"], "Danger: this long after the last line's voice", "num", { step: 0.5, unit: "s" })}
  </div>
  <div><h3>Choices, open and decided</h3>
  ${ruleRow(["choices", "battle_cuts_milestones"], "Battle lines cut milestones in a stage", "bool", { o: "O13" })}
  ${ruleRow(["choices", "evaluation_in_stage"], "The evaluation's remarks in a stage", "bool", { o: "O15" })}
  ${ruleRow(["choices", "pack_class"], "A pack may give a line another class: lower or raise (decided), lower only (the draft's), or none", "select", { o: "O16", options: ["lower_or_raise", "lower", "none"] })}
  ${ruleRow(["choices", "pack_sense"], "A pack may set a take's or a line's sense: any (decided), neutral on a praise line only (the draft's), or none", "select", { o: "O3", options: ["any", "neutral_on_praise", "none"] })}
  ${ruleRow(["choices", "comment_cuts_intro"], "Song select's comment cuts the intro (section 2.8)", "bool")}
  ${ruleRow(["choices", "end_line"], "A results line over the play's end line (D2): queue, cut or drop past the bound (decided: cut)", "select", { o: "O17", options: ["queue", "cut", "drop"] })}
  ${ruleRow(["choices", "end_line_bound"], "The bound: the most it waits (decided: 3 s)", "num", { o: "O17", step: 0.25, unit: "s" })}
  ${ruleRow(["choices", "after_skip"], "After a press skips the reveal (D3), the landing's lines (decided: the first)", "select", { o: "O18", options: ["all", "first", "nothing"] })}
  ${ruleRow(["choices", "results_at_most"], "Results lines a landing says, the cheer apart (decided: no cap)", "optnum", { o: "O19", step: 1 })}
  ${ruleRow(["choices", "results_shape"], "Under DDI, where the lamp is said and the results' order, from a play's facts: the lamp at the play's end (decided), or the earlier proposals, lamp then grade (round AV6) and grade first (round AV5)", "select", { o: "O21", options: ["lamp_at_end", "lamp_then_grade", "grade_first"] })}
  ${ruleRow(["choices", "absolute_end"], "Under the lamp at the play's end, Absolute Dito's end: cleared (decided 2026-12-16; in a battle stage the highest mark where the play has one) or silent (the earlier assumption)", "select", { o: "2.14", options: ["cleared", "silent"] })}
  ${ruleRow(["choices", "end_full_combo"], "Under lamp then grade alone (an earlier proposal; fallen away): the end's full combo: the lamp waits, both, or the results leave it", "select", { o: "O20", options: ["lamp_waits", "both", "results_leave"] })}
  <p class="small muted">Not switches here: O1 is the table itself (edit it above); O2 (chains or a shipped script) and O14 (when hot and good move to the evaluation) are the lines' layer; O6 to O12 are about how moments are made (song select's, trouble spots', the next letter's, a replay's, the comeback): the scenarios script those moments, so the director has nothing to switch.</p>
  </div>
  </div>
  <h3>Kinds of moment</h3>
  <table class="small"><tr><th>Kind</th><th>Where</th><th>Class</th><th>Order</th><th>Sense</th><th>Worth saying for (s)</th><th>Family</th><th>Line</th></tr>
  ${r.kinds.map((k, i) => { const dk = d.kinds.find((x) => x.id === k.id) || {}; const ch = JSON.stringify(k) !== JSON.stringify(dk); return `<tr${ch ? ' class="changed"' : ""}><td>${esc(k.id)} ${k.origin === "draft" ? '<span class="tag draft">draft</span>' : ""}${ch ? ' <span class="tag changed">changed</span>' : ""}</td><td>${k.group}</td><td><select data-kind="${i}" data-field="class">${CLASSES.map((c) => `<option${c === k.class ? " selected" : ""}>${c}</option>`).join("")}</select></td><td><input type="number" data-kind="${i}" data-field="order" value="${k.order}" step="1" min="0" max="255"></td><td>${k.sense.replace("_", " ")}</td><td><input type="number" data-kind="${i}" data-field="worth" value="${k.worth ?? ""}" step="0.1" min="0" placeholder="no limit"></td><td>${esc(k.family || "")}</td><td>${esc(k.line || "")}</td></tr>`; }).join("")}
  </table>
  <h3>What each place tells</h3>
  <table class="small"><tr><th>Place</th><th>Groups</th><th>Left out</th></tr>${r.places.map((p) => `<tr><td>${p.place}</td><td>${p.groups.join(", ") || "nothing"}</td><td>${(p.without || []).join(", ")}</td></tr>`).join("")}</table>
  </details>`;

  const apply = () => { if (S.editing === 1) S.rulesBTouched = true; rerun(); };
  $("everything").ontoggle = (ev) => { S.everything = ev.target.open; };
  for (const b of host.querySelectorAll("[data-resetpath]")) {
    b.onclick = () => {
      const path = JSON.parse(b.dataset.resetpath);
      const v = get(d, path);
      if (v === undefined) delete get(r, path.slice(0, -1))[path[path.length - 1]];
      else set(r, path, clone(v));
      apply();
    };
  }
  for (const el of host.querySelectorAll("[data-choice]")) {
    el.onchange = () => {
      const c = sheetsFor(r).choices.find((x) => x.id === el.dataset.choice);
      set(r, c.path, el.value === "b" ? clone(c.value) : clone(get(d, c.path)));
      apply();
    };
  }
  for (const b of host.querySelectorAll("[data-showchoice]")) {
    b.onclick = () => showChoice(sheetsFor(r).choices.find((x) => x.id === b.dataset.showchoice));
  }
  for (const radio of host.querySelectorAll('input[name="editing"]')) radio.onchange = () => { S.editing = +radio.value; renderRules(); };
  if ($("copyab")) $("copyab").onclick = () => { S.rules[1] = clone(S.rules[0]); S.rulesBTouched = true; rerun(); };
  $("resetall").onclick = () => { S.rules[S.editing] = clone(S.defaults.rules); rerun(); };
  for (const s of host.querySelectorAll("[data-cell]")) {
    s.onchange = () => { const [a, b] = s.dataset.cell.split(","); r.table[a][b] = s.value; apply(); };
  }
  for (const c of host.querySelectorAll("[data-hoc]")) {
    c.onchange = () => {
      r.higher_order_cuts = CLASSES.filter((k) => host.querySelector(`[data-hoc="${k}"]`).checked);
      apply();
    };
  }
  for (const row of host.querySelectorAll(".rule[data-path]")) {
    const path = JSON.parse(row.dataset.path);
    const ms = row.dataset.ms === "1";
    const read = (el) => {
      if (row.dataset.kind === "bool") return el.checked;
      if (row.dataset.kind === "select") return el.value;
      if (row.dataset.kind === "optnum") return el.value === "" ? null : Math.max(0, +el.value | 0);
      const n = +el.value;
      return ms ? n / 1000 : n;
    };
    for (const el of row.querySelectorAll("input, select")) {
      el.onchange = () => { set(r, path, read(el)); apply(); };
      if (el.type === "range") el.oninput = () => { set(r, path, read(el)); apply(); };
    }
    const reset = row.querySelector("[data-reset]");
    if (reset) reset.onclick = () => { set(r, path, clone(get(S.defaults.rules, path))); apply(); };
  }
  for (const el of host.querySelectorAll("[data-kind][data-field]")) {
    el.onchange = () => {
      const k = r.kinds[+el.dataset.kind];
      const f = el.dataset.field;
      if (f === "class") k.class = el.value;
      else if (f === "order") k.order = Math.max(0, Math.min(255, +el.value | 0));
      else if (f === "worth") { if (el.value === "") delete k.worth; else k.worth = +el.value; }
      apply();
    };
  }
}

// ---------------------------------------------------------------- lines

function lineOfPack(id) {
  const p = pack().director;
  if (p.lines.some((l) => l.id === id)) return { line: id, fell: false };
  const fb = (p.fallbacks[id] || []).find((f) => p.lines.some((l) => l.id === f));
  return fb ? { line: fb, fell: true } : null;
}

// The sheets, the rules in sentences and the open choices, from the core
// under the rules given (cached by the rules' text).
function sheetsFor(rules) {
  const key = JSON.stringify(rules);
  if (S.sheetCache?.key !== key) S.sheetCache = { key, data: S.core.sheets({ rules }) };
  return S.sheetCache.data;
}

const SHEET_GROUPS = [
  ["play", "In a play (and a battle stage)"],
  ["battle", "In a battle stage"],
  ["results", "On the results"],
  ["select", "On song select"],
];

// How the kinds of moment went in the scenario shown, by kind.
function kindStats(set) {
  const m = {};
  for (const e of S.out[set].run.trace) {
    const k = (m[e.kind] ||= { raised: 0, said: 0, cut: 0, late: 0, dropped: 0, reasons: {} });
    k.raised++;
    if (e.fate === "said" || e.fate === "waited_then_said" || e.fate === "said_then_cut") k.said++;
    if (e.fate === "said_then_cut") k.cut++;
    if (e.fate === "waited_then_said") k.late++;
    if (e.fate === "dropped" || e.fate === "told") {
      k.dropped++;
      const d = e.steps.find((st) => st.step === "dropped");
      const why = d ? d.reason.why : "";
      k.reasons[why] = (k.reasons[why] || 0) + 1;
    }
  }
  return m;
}

const statText = (st) => st
  ? `raised ${st.raised}, said ${st.said}, cut ${st.cut}, late ${st.late}, dropped ${st.dropped}${Object.keys(st.reasons).length ? ` (${Object.entries(st.reasons).map(([w, n]) => `${w.replace(/_/g, " ")} ${n}`).join(", ")})` : ""}`
  : '<span class="muted">not raised</span>';

function isProvisional(line) {
  return !!S.provisional?.lines.some((l) => l.line === line);
}

function renderLines() {
  const host = $("lines");
  const sets = S.compare ? [0, 1] : [0];
  const stats = sets.map(kindStats);
  const data = sheetsFor(S.rules[0]);
  const sheet = data.sheets.find((x) => x.id === S.sheetId) || data.sheets[0];
  S.sheetId = sheet.id;
  const p = pack();
  const list = SHEET_GROUPS.map(([g, title]) => {
    const items = data.sheets.filter((x) => x.group === g);
    if (!items.length) return "";
    return `<h4>${esc(title)}</h4><ul>${items.map((x) => `<li><a href="#" data-sheet="${x.id}"${x.id === sheet.id ? ' aria-current="true"' : ""}>${esc(x.title)}</a>${x.decided ? ' <span class="tag decided">decided</span>' : x.origin === "draft" && !/proposed/i.test(x.title) ? ' <span class="tag draft">proposed</span>' : ""}${x.lines.some(isProvisional) ? ' <span class="tag">provisional texts</span>' : ""}</li>`).join("")}</ul>`;
  }).join("");
  // Each of the sheet's lines in the chosen pack: its own takes, its
  // fallback's, or silence; each take with what it says and a play button.
  const takes = sheet.lines.map((id) => {
    const res = lineOfPack(id);
    if (!res) return `<div><code>${esc(id)}</code>: <span class="missing">silent in this pack</span> (neither the line nor a fallback)</div>`;
    const l = p.director.lines.find((x) => x.id === res.line);
    return `<div><code>${esc(id)}</code>${res.fell ? `: the pack lacks it; its fallback <code>${esc(res.line)}</code> is said` : ""}
      <ul class="takes">${l.takes.map((t, i) => {
        const info = takeInfo(p, res.line, i) || {};
        return `<li><button type="button" class="playtake" data-line="${esc(res.line)}" data-take="${i}" title="Play this take">Play</button> ${info.text ? `"${esc(info.text)}"` : `<span class="muted">${esc((t.file || "no sound").split("/").pop())}</span>`} <span class="muted small">${t.voiced.toFixed(2)} s voiced of ${t.length.toFixed(2)}${info.provisional ? info.made ? "" : ", assumed: not made yet" : ""}</span>${info.provisional ? ' <span class="tag draft">provisional</span>' : ""}</li>`;
      }).join("")}</ul></div>`;
  }).join("");
  const raisers = {};
  for (const play of S.defaults.plays) for (const b of play.branches) (raisers[b.kind] ||= []).push(`${play.title}: ${b.when}`);
  const r = S.rules[0];
  host.innerHTML = `<div class="sheets">
  <nav class="sheetlist" aria-label="Every line">${list}</nav>
  <article class="sheet">
    <h3>${esc(sheet.title)} ${sheet.decided && sheet.origin === "draft" ? '<span class="tag decided">decided: not in the game yet</span>' : sheet.origin === "draft" ? '<span class="tag draft">proposed: not in the game yet</span>' : sheet.decided ? '<span class="tag today">in the game today</span> <span class="tag decided">a change decided, not built</span>' : '<span class="tag today">in the game today</span>'}</h3>
    <p class="small">${sheet.lines.map((l) => `<code>${esc(l)}</code>`).join(", ")}</p>
    <dl>${sheet.rows.map((row) => `<dt>${esc(row.label)}</dt><dd>${row.items.length === 1 ? esc(row.items[0]) : `<ul>${row.items.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>`}</dd>`).join("")}
    <dt>In this pack (${esc(p.title)})</dt><dd>${takes}</dd>
    <dt>In the scenario shown${S.compare ? " (A, B)" : ""}</dt><dd>${stats.map((m, i) => `${S.compare ? `${"AB"[i]}: ` : ""}${statText(m[sheet.kind])}`).join("<br>")}</dd></dl>
    <p><button type="button" id="showsheet">Show me</button> <span class="small muted">opens the scenario <i>${esc(S.index.find((x) => x.id === sheet.show)?.title || sheet.show)}</i> with this line's moment selected.</span></p>
    <p class="small muted">Made by the core from the rules${S.compare ? " A" : ""} and the lines' catalog; what is said of the game today was read from its code (<code>study/src/sheets.rs</code>). Change a rule and the sheet changes.</p>
  </article></div>
  <details${S.linesAll ? " open" : ""} id="linesall"><summary>Every kind of moment in this scenario</summary>
  <table class="small"><tr><th>Kind</th><th>Raised by</th><th>Class · sense</th><th>Cuts / waits behind / dropped behind</th><th>Cut by</th><th>Line in this pack</th>${sets.map((s) => `<th>In this scenario${S.compare ? ` (${"AB"[s]})` : ""}</th>`).join("")}</tr>
  ${r.kinds.map((k) => {
    const pw = powers(r, k);
    const res = k.line ? lineOfPack(k.line) : null;
    return `<tr><td><b>${esc(k.id)}</b> ${k.origin === "draft" ? '<span class="tag draft">draft</span>' : ""}</td>
    <td>${(raisers[k.id] || []).map(esc).join("<br>") || '<span class="muted">the director itself</span>'}</td>
    <td class="class-${k.class}">${k.class} · ${k.sense.replace("_", " ")}${k.order ? ` · order ${k.order}` : ""}${k.worth != null ? ` · worth ${k.worth} s` : ""}</td>
    <td>cuts: ${pw.cuts.join(", ") || "none"}<br>waits behind: ${pw.waits.join(", ") || "none"}<br>dropped behind: ${pw.drops.join(", ") || "none"}${pw.extra.length ? "<br>" + pw.extra.map(esc).join("<br>") : ""}</td>
    <td>${pw.cutBy.join(", ") || "nothing"}</td>
    <td>${!k.line ? '<span class="muted">never said itself</span>' : !res ? `<span class="missing">silent: the pack has neither ${esc(k.line)} nor a fallback</span>` : res.fell ? `falls back to <code>${esc(res.line)}</code>` : `<code>${esc(k.line)}</code>`}</td>
    ${stats.map((m) => `<td>${statText(m[k.id])}</td>`).join("")}</tr>`;
  }).join("")}</table></details>`;
  for (const a of host.querySelectorAll("[data-sheet]")) {
    a.onclick = (ev) => { ev.preventDefault(); S.sheetId = a.dataset.sheet; renderLines(); };
  }
  $("linesall").ontoggle = (ev) => { S.linesAll = ev.target.open; };
  $("showsheet").onclick = () => showSheet(sheet);
  for (const b of host.querySelectorAll(".playtake")) b.onclick = () => playTake(b.dataset.line, +b.dataset.take);
}

// Opens a sheet's scenario with its line's moment selected, and the
// timeline in view.
function showSheet(sheet) {
  chooseScenario(sheet.show);
  const set = 0;
  const e = S.out[set].run.trace.find((x) => x.kind === sheet.kind && x.fate !== "noted");
  if (e) S.select(set, e.id);
  $("timelines").scrollIntoView({ block: "start" });
}
S.showSheet = (id) => showSheet(sheetsFor(S.rules[0]).sheets.find((x) => x.id === id));

// Plays one take of a line in the chosen pack, its context made in the
// press; a take with no sound is a short tone, its text in the status.
function playTake(lineId, i) {
  if (S.audio) stopAudio();
  const p = pack();
  const info = takeInfo(p, lineId, i);
  const ctx = new AudioContext();
  ctx.resume();
  const master = ctx.createGain();
  master.gain.value = +$("volume").value;
  master.connect(ctx.destination);
  S.audio = { ctx, master, sources: [] };
  $("play").textContent = "Stop";
  const said = `${lineId}${info?.text ? ` "${info.text}"` : ""}`;
  const file = info?.take.file;
  const tone = () => {
    const o = ctx.createOscillator();
    o.frequency.value = 523.25;
    const env = ctx.createGain();
    const t = ctx.currentTime + 0.05;
    env.gain.setValueAtTime(0, t);
    env.gain.linearRampToValueAtTime(0.3, t + 0.01);
    env.gain.linearRampToValueAtTime(0, t + 0.15);
    o.connect(env).connect(master);
    o.start(t);
    o.stop(t + 0.2);
    $("status").textContent = `${said}: no sound yet (a tone)`;
    setTimeout(() => { if (S.audio?.ctx === ctx) stopAudio(); }, 400);
  };
  if (!file || !p.url) return tone();
  $("status").textContent = `Decoding ${said}…`;
  fetch(p.url(file))
    .then((res) => { if (!res.ok) throw new Error(res.status); return res.arrayBuffer(); })
    .then((b) => ctx.decodeAudioData(b))
    .then((buf) => {
      if (S.audio?.ctx !== ctx) return;
      const src = ctx.createBufferSource();
      src.buffer = buf;
      src.connect(master);
      src.start();
      src.onended = () => { if (S.audio?.ctx === ctx) stopAudio(); };
      S.audio.sources.push(src);
      $("status").textContent = `Playing ${said}`;
    })
    .catch(() => { if (S.audio?.ctx === ctx) tone(); });
}

// ---------------------------------------------------------------- the pack

function renderPackView() {
  const host = $("packview");
  const p = pack();
  const scan = p.scan;
  const lines = S.defaults.lines;
  const dir = p.director;
  const have = new Map(dir.lines.map((l) => [l.id, l]));
  const takesOf = (id) => (scan ? scan.takes.filter((t) => t.events.includes(id)) : []);
  const groups = ["play", "battle", "results", "menu"];
  const resolve = (id) => {
    if (have.has(id)) return null;
    const fb = (dir.fallbacks[id] || []).find((f) => have.has(f));
    return fb ? `falls back to <code>${esc(fb)}</code>` : `<span class="missing">silent</span>${dir.fallbacks[id]?.length ? ` (none of ${dir.fallbacks[id].map(esc).join(", ")})` : ""}`;
  };
  host.innerHTML = `<h3>${esc(p.title)}</h3>
  ${scan ? `<p class="small">Read by the game's own code (the library's scan and pool${scan.scripted ? ", its <code>announcer.lua</code> run on the sandboxed Lua in the wasm" : ""}): ${esc(scan.name)}, ${scan.declared ? "declared by <code>announcer.ini</code>" : "no <code>announcer.ini</code>"}${scan.script_refused ? `, <span class="missing">its script refused: ${esc(scan.script_refused)}</span> (its folders speak)` : ""}; languages ${scan.languages.join(", ") || "none"}${scan.mixed ? ", offered mixed" : ""}; ${scan.takes.length} takes; this choice: <b>${esc(p.lang || "its only one")}</b>.
  ${scan.tags.length ? `Tags: ${scan.tags.map((t) => esc(t.name)).join(", ")}.` : ""} ${scan.unused.length ? `Lines the game does not speak: ${scan.unused.map(esc).join(", ")}.` : ""} ${scan.unknown.length ? `Folders no line names: ${scan.unknown.map(esc).join(", ")}.` : ""} ${scan.ignored ? `${scan.ignored} files passed over.` : ""}</p>` : ""}
  ${p.assumed.length ? `<p class="small missing">${p.assumed.length} sounds' lengths assumed (not measured): ${p.assumed.slice(0, 6).map(esc).join(", ")}${p.assumed.length > 6 ? "…" : ""}</p>` : `<p class="small muted">Every length measured (decoded, its tail found by the game's own <code>voice-tail-v0</code>).</p>`}
  <button type="button" id="editpack">Edit a copy of this pack</button>
  ${p.editable ? editablePack(p) : ""}
  ${groups.map((g) => `<h3>Lines spoken ${g === "menu" ? "on song select" : g === "battle" ? "in a battle" : g === "results" ? "on the results" : "in play"}</h3>
  <table class="small"><tr><th>Line</th><th>Who named it</th><th>In this pack</th><th>Takes (file, language, tags, weight, length / voiced)</th></tr>
  ${lines.filter((l) => l.spoken === g).map((l) => { const pl = have.get(l.id); const tk = takesOf(l.id); return `<tr><td><code>${esc(l.id)}</code></td><td>${l.origin === "draft" ? '<span class="tag draft">draft</span>' : l.origin}</td><td>${pl ? `${pl.takes.length} take${pl.takes.length === 1 ? "" : "s"}` : resolve(l.id)}</td><td>${pl ? `<details><summary>${pl.takes.length}</summary>${pl.takes.map((t) => { const s = tk.find((x) => x.file === t.file); return `<div><code>${esc(t.file || "(no file)")}</code>${s ? ` · ${esc(s.lang || "any")} · ${s.tags.map(esc).join(" ") || "no tags"} · weight ${s.weight}` : ""} · ${t.length.toFixed(2)} / ${t.voiced.toFixed(2)} s${t.sense ? ` · ${t.sense.replace(/_/g, " ")}` : ""}</div>`; }).join("")}</details>` : ""}</td></tr>`; }).join("")}</table>`).join("")}`;
  $("editpack").onclick = () => {
    const copy = {
      ...p, id: "edited", title: `Edited: ${p.title.replace(/^Edited: /, "")}`, editable: true,
      director: clone(p.director),
    };
    const i = S.packs.findIndex((x) => x.id === "edited");
    if (i >= 0) S.packs[i] = copy; else S.packs.push(copy);
    S.packId = "edited";
    fillPackSelect();
    rerun();
  };
  if (p.editable) wireEditable(p);
}

function editablePack(p) {
  const ids = [...new Set([...S.defaults.lines.map((l) => l.id), ...p.director.lines.map((l) => l.id)])];
  return `<h3>Editing this copy</h3><p class="small muted">Remove or add a line, change a take's lengths, give a line another class (O16: lower or raise) or set a take's sense (O3: any). The studio warns where either differs from the event's own (round S7b). The director runs on this copy at once.</p>
  <div class="rule"><select id="addline">${ids.filter((id) => !p.director.lines.some((l) => l.id === id)).map((id) => `<option>${esc(id)}</option>`).join("")}</select><button type="button" id="addlinebtn">Add the line (one take, 1.6 / 1.1 s)</button></div>
  <table class="small"><tr><th>Line</th><th>Class (O16)</th><th>Takes: length / voiced (s), sense (O3)</th><th></th></tr>
  ${p.director.lines.map((l, i) => `<tr><td><code>${esc(l.id)}</code></td><td><select data-l="${i}" data-f="class"><option value="">its moment's</option>${CLASSES.map((c) => `<option${l.class === c ? " selected" : ""}>${c}</option>`).join("")}</select></td>
  <td>${l.takes.map((t, j) => `<span><input type="number" step="0.05" data-l="${i}" data-t="${j}" data-f="length" value="${t.length}"> / <input type="number" step="0.05" data-l="${i}" data-t="${j}" data-f="voiced" value="${t.voiced}"> <select data-l="${i}" data-t="${j}" data-f="sense"><option value="">its event's</option>${["praise", "bad_news", "neutral"].map((x) => `<option${t.sense === x ? " selected" : ""}>${x}</option>`).join("")}</select></span>`).join(" ")}</td>
  <td><button type="button" data-remove="${i}">Remove</button></td></tr>`).join("")}</table>`;
}

function wireEditable(p) {
  const host = $("packview");
  $("addlinebtn").onclick = () => {
    p.director.lines.push({ id: $("addline").value, takes: [{ length: 1.6, voiced: 1.1 }] });
    rerun();
  };
  for (const b of host.querySelectorAll("[data-remove]")) b.onclick = () => { p.director.lines.splice(+b.dataset.remove, 1); rerun(); };
  for (const el of host.querySelectorAll("[data-l][data-f]")) {
    el.onchange = () => {
      const l = p.director.lines[+el.dataset.l];
      const f = el.dataset.f;
      if (f === "class") { if (el.value) l.class = el.value; else delete l.class; }
      else {
        const t = l.takes[+el.dataset.t];
        if (f === "sense") { if (el.value) t.sense = el.value; else delete t.sense; } else t[f] = +el.value;
      }
      rerun();
    };
  }
}

// A folder chosen in the page: read here, never sent anywhere.
async function readFolder(files) {
  if (!files.length) return;
  const status = $("status");
  const texts = {};
  const byPath = {};
  for (const f of files) {
    const path = f.webkitRelativePath || f.name;
    byPath[path] = f;
    if (/(^|\/)announcer\.(ini|lua)$/i.test(path)) texts[path] = await f.text();
  }
  const root = files[0].webkitRelativePath.split("/")[0] || "root";
  const scanned = S.core.scan({ files: files.map((f) => [f.webkitRelativePath || f.name, f.size]), texts, root, game: "en" });
  if (!scanned.packs.length) {
    status.textContent = "No announcer found in that folder (the game's scan needs three or more line folders, or an announcer.ini).";
    return;
  }
  const urls = {};
  const url = (file) => (urls[file] ||= byPath[file] ? URL.createObjectURL(byPath[file]) : null);
  // Lengths: decoded here (no sound plays: an offline context), the tail
  // found by the game's own measure in the wasm.
  const sounds = [...new Set(scanned.packs.flatMap((p) => Object.values(p.resolved).flatMap((l) => Object.values(l).flat())))];
  const lengths = {};
  const ctx = new OfflineAudioContext(1, 1, 48000);
  let n = 0;
  for (const file of sounds) {
    status.textContent = `Measuring ${++n} of ${sounds.length} sounds…`;
    try {
      const buf = await ctx.decodeAudioData(await byPath[file].arrayBuffer());
      const ch = [...Array(buf.numberOfChannels)].map((_, i) => buf.getChannelData(i));
      lengths[file] = [buf.duration, S.core.voiced(ch, buf.sampleRate)];
    } catch {
      // Left out: its length is assumed, and the page says so.
    }
  }
  let first = null;
  scanned.packs.forEach((scan, i) => {
    for (const lang of Object.keys(scan.resolved)) {
      const p = addPack({ id: `picked-${i}-${lang}`, title: `Picked: ${scan.name}${lang ? `, ${lang}` : ""}`, scan, lang, lengths, url });
      first ||= p;
    }
  });
  S.packId = first.id;
  fillPackSelect();
  status.textContent = `Read ${scanned.packs.length} announcer${scanned.packs.length === 1 ? "" : "s"} from the folder (in this page only).`;
  rerun();
}

// ---------------------------------------------------------------- happenings

const TEMPLATES = {
  first_note: {}, hit: { combo: 100 }, miss: { combo: 60 }, life_lost: { left: 2 }, danger: {}, safe: {},
  comment: { which: "good" }, evaluation: { state: "strong" }, spot_clean: { first: false },
  spot_ahead: { spot: 4 }, life: { life: 0.15 }, notes: { to: 30, every: 0.25 },
  opening: { which: "ready" }, play_end: { outcome: "cleared" }, battle: { event: "attack_incoming", until: null },
  results: { kind: "grade", line: "evaluation aaa" }, select: { which: "comment_new" }, quit: {}, restart: {},
  results_open: { grade: "S", says: [{ kind: "grade", line: "evaluation a" }] },
  // Optional on a results opening: "skip": { "at": 2, "by": "key" }, "covered": 3,
  // "reveal": "wheel" | "reduced_motion" | "none".
  // Or, under DDI, what the play came to, in place of "says": "facts":
  // { "lamp": "break_flag", "first_clear": false, "new_record": true,
  // "near_next": false }. Its results' lines are raised by O21 (and, under
  // round AV6's lamp then grade, O20); under the decided lamp at the
  // play's end, the end's lines too, read from the lamp, in place of the
  // play_end happenings.
};

function renderHappenings() {
  const host = $("happenings");
  if (!S.scenario) return;
  const order = S.scenario.happenings.map((h, i) => [h, i]).sort((a, b) => a[0].at - b[0].at);
  host.innerHTML = `<p><b>${esc(S.scenario.title)}</b>${S.edited ? ' <span class="tag changed">edited</span>' : ""} <span class="muted">${esc(S.scenario.place)}</span></p><p class="small">${esc(S.scenario.about)}</p>${S.scenario.sets?.length ? `<p class="small"><span class="tag changed">sets for itself</span> ${S.scenario.sets.map((x) => `${esc(x.path.join(" ").replace(/_/g, " "))}: ${esc(JSON.stringify(x.value))}`).join("; ")} (over the rules shown)</p>` : ""}
  <p class="small muted">Scripted: each happening is written here and made into moments by a thin piece of the study (<code>study.rs</code>), never by the game. Today's moments and the draft's (marked on the Rules tab) are both made from them.</p>
  <table class="small"><tr><th>At (s)</th><th>What</th><th>Its details (JSON)</th><th></th></tr>
  ${order.map(([h, i]) => { const { what, at, ...rest } = h; return `<tr${S.selected?.happening === i ? ' class="changed"' : ""}><td><input type="number" step="0.01" data-h="${i}" data-f="at" value="${at}"></td><td>${what.replace(/_/g, " ")}</td><td><input size="40" data-h="${i}" data-f="rest" value="${esc(JSON.stringify(rest))}"></td><td><button type="button" data-del="${i}">Remove</button></td></tr>`; }).join("")}
  </table>
  <div class="rule">Add <select id="addwhat">${Object.keys(TEMPLATES).map((w) => `<option>${w}</option>`).join("")}</select> at <input type="number" id="addat" step="0.01" value="${S.cursor.toFixed(2)}"> <button type="button" id="addbtn">Add</button>
  <button type="button" id="resetsc">Back to the preset</button> <button type="button" id="exportsc">Show as JSON</button></div>
  <textarea id="scjson" rows="8" cols="80" hidden></textarea>`;
  for (const el of host.querySelectorAll("[data-h]")) {
    el.onchange = () => {
      const h = S.scenario.happenings[+el.dataset.h];
      if (el.dataset.f === "at") h.at = +el.value;
      else {
        try {
          const rest = JSON.parse(el.value);
          for (const k of Object.keys(h)) if (k !== "what" && k !== "at") delete h[k];
          Object.assign(h, rest);
        } catch { el.style.borderColor = "var(--dropped)"; return; }
      }
      S.edited = true;
      rerun();
    };
  }
  for (const b of host.querySelectorAll("[data-del]")) b.onclick = () => { S.scenario.happenings.splice(+b.dataset.del, 1); S.selected = null; S.edited = true; rerun(); };
  $("addbtn").onclick = () => {
    const what = $("addwhat").value;
    const h = { what, at: +$("addat").value, ...clone(TEMPLATES[what]) };
    if (h.until === null) delete h.until;
    if (what === "spot_ahead") h.spot = +(h.at + 4).toFixed(2);
    S.scenario.happenings.push(h);
    S.edited = true;
    rerun();
  };
  $("resetsc").onclick = () => { S.edited = false; chooseScenario(S.scenarioId); };
  $("exportsc").onclick = () => { const t = $("scjson"); t.hidden = false; t.value = JSON.stringify(S.scenario, null, 2); };
}

// ---------------------------------------------------------------- checks

// The same inputs as the native golden tests, run here in the wasm,
// compared as text with the golden files.
export async function checkGolden() {
  const p = await (await fetch("golden/pack.json")).json();
  const results = [];
  for (const { id } of S.index) {
    const got = S.core.runText({ pack: p, scenario: S.presets[id] });
    const want = compact(await (await fetch(`golden/${id}.json`)).text());
    results.push({ id, same: got === want });
  }
  return results;
}
S.checkGolden = checkGolden;

function renderChecks() {
  const host = $("checks");
  if (host.dataset.ready) return;
  host.dataset.ready = 1;
  host.innerHTML = `<p class="small">The native tests (<code>cargo test -p ddi-director-study --test golden</code>) check each scenario's trace against <code>golden/</code>. This runs the same inputs here, in the wasm, and compares the text.</p><button type="button" id="rungolden">Compare with the golden traces</button><div id="goldenout"></div>`;
  $("rungolden").onclick = async () => {
    const r = await checkGolden();
    $("goldenout").innerHTML = `<p>${r.every((x) => x.same) ? `All ${r.length} the same.` : `<span class="missing">${r.filter((x) => !x.same).length} differ.</span>`}</p><ul>${r.map((x) => `<li>${x.same ? "same" : '<span class="missing">different</span>'}: ${esc(x.id)}</li>`).join("")}</ul>`;
  };
}

// ---------------------------------------------------------------- play

// Plays the scenario's commands through the pack's own sounds, with the
// fades the commands ask for. The context is made and resumed in the
// press; a line with no sound is a short tone, its name in the status.
function play() {
  if (S.audio) { stopAudio(); return; }
  const ctx = new AudioContext();
  ctx.resume();
  const master = ctx.createGain();
  master.gain.value = +$("volume").value;
  master.connect(ctx.destination);
  S.audio = { ctx, master, sources: [] };
  $("play").textContent = "Stop";
  const out = S.out[0];
  const p = pack();
  const from = Math.max(S.scenario.from, Math.min(S.cursor, S.scenario.to - 0.5));
  const starts = out.run.commands.filter((c) => c.do === "start" && c.sound_end > from);
  const fades = Object.fromEntries(out.run.commands.filter((c) => c.do === "fade").map((c) => [c.sound, c]));
  $("status").textContent = "Decoding the sounds…";
  Promise.all(starts.map(async (c) => {
    const url = c.file && p.url ? p.url(c.file) : null;
    if (!url) return [c, null];
    try { return [c, await ctx.decodeAudioData(await (await fetch(url)).arrayBuffer())]; } catch { return [c, null]; }
  })).then((decoded) => {
    if (!S.audio || S.audio.ctx !== ctx) return;
    const t0 = ctx.currentTime + 0.15;
    const at = (t) => t0 + (t - from);
    for (const [c, buf] of decoded) {
      const gain = ctx.createGain();
      gain.connect(master);
      let src;
      if (buf) {
        src = ctx.createBufferSource();
        src.buffer = buf;
        const offset = Math.max(0, from - c.at);
        src.connect(gain);
        src.start(at(Math.max(c.at, from)), offset);
      } else {
        // No sound for this line: a short neutral tone.
        src = ctx.createOscillator();
        src.frequency.value = 523.25;
        const env = ctx.createGain();
        env.gain.setValueAtTime(0, at(c.at));
        env.gain.linearRampToValueAtTime(0.3, at(c.at) + 0.01);
        env.gain.linearRampToValueAtTime(0, at(c.at) + 0.15);
        src.connect(env).connect(gain);
        if (c.at >= from) { src.start(at(c.at)); src.stop(at(c.at) + 0.2); }
      }
      const f = fades[c.sound];
      if (f && f.at >= from) {
        const curve = new Float32Array(32).map((_, i) => fadeGain(f.shape, i / 31));
        gain.gain.setValueCurveAtTime(curve, at(f.at), Math.max(0.005, f.seconds));
        try { src.stop(at(f.at) + f.seconds + 0.01); } catch { /* already stopped */ }
      }
      S.audio.sources.push(src);
    }
    const tick = () => {
      if (!S.audio || S.audio.ctx !== ctx) return;
      S.cursor = from + (ctx.currentTime - t0);
      const { sp, mode } = voiceAt(0, S.cursor);
      const line = sp && mode !== "quiet" ? sp.line : null;
      const c = line ? decoded.find(([x]) => x.entry === sp.entry) : null;
      const said = line ? out.run.trace[sp.entry]?.steps.find((st) => st.step === "said") : null;
      const text = said ? takeInfo(p, line, said.take)?.text : null;
      $("status").textContent = line ? `Speaking: ${line}${text ? ` "${text}"` : ""}${c && !c[1] ? " (no sound: a tone)" : ""}` : "Playing…";
      renderTimelines();
      renderCursor();
      if (S.cursor > S.scenario.to) stopAudio();
      else requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
}

function stopAudio() {
  if (!S.audio) return;
  S.audio.ctx.close();
  S.audio = null;
  $("play").textContent = "Play";
  $("status").textContent = "";
}

init();
