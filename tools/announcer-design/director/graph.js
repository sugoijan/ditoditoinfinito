// The study's graphs, laid out from the core's data: a type of play's
// phases and the branches (moments) raised in them, with what the rules
// let the director do with each and the pack's pool for its line; and
// the director's own small state machine. Nothing is drawn by hand.

export const CLASSES = ["opening", "urgent", "outcome", "event", "remark"];

const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const fit = (s, px) => {
  const n = Math.max(4, Math.floor(px / 6.3));
  return s.length > n ? s.slice(0, n - 1) + "…" : s;
};

// What the rules let a moment of this kind do, read from the rules
// object the core runs (no rule restated).
export function powers(rules, kind) {
  const row = rules.table[kind.class];
  const of = (a) => CLASSES.filter((c) => row[c] === a);
  const cutBy = CLASSES.filter((c) => rules.table[c][kind.class] === "cut");
  const extra = [];
  if (rules.higher_order_cuts.includes(kind.class)) extra.push(`a higher order of ${kind.class} cuts a lower one`);
  if (kind.tags?.includes("retort") && rules.retort.enabled) extra.push(rules.retort.cuts ? "cuts the praise it answers (O4)" : "follows the praise it answers (O4)");
  if (kind.tags?.includes("comment") && rules.choices.comment_cuts_intro) extra.push("cuts the intro");
  if (kind.group === "battle" && rules.choices.battle_cuts_milestones) extra.push("cuts a milestone (O13)");
  if (kind.tags?.includes("stop")) extra.push("ends the line speaking and everything waiting");
  return { cuts: of("cut"), waits: of("wait"), drops: of("drop"), cutBy, extra };
}

function toldIn(rules, kind, place) {
  const rule = rules.places.find((p) => p.place === place);
  if (!rule) return false;
  const evalOff = place === "stage" && kind.tags?.includes("evaluation") && !rules.choices.evaluation_in_stage;
  return rule.groups.includes(kind.group) && !(kind.tags || []).some((t) => (rule.without || []).includes(t)) && !evalOff;
}

// The line a kind asks for in this pack: its own, its fallback, or none.
function pool(pack, line) {
  const dir = pack.director;
  const find = (id) => dir.lines.find((l) => l.id === id);
  let used = find(line);
  let fell = null;
  if (!used) {
    fell = (dir.fallbacks[line] || []).find((f) => find(f));
    used = fell ? find(fell) : null;
  }
  if (!used) return { text: `silent (no ${line}${dir.fallbacks[line]?.length ? " nor its fallbacks" : ""})`, silent: true };
  const scanned = pack.scan ? pack.scan.takes.filter((t) => used.takes.some((u) => u.file === t.file)) : [];
  const langs = [...new Set(scanned.map((t) => t.lang || "any"))];
  const weights = [...new Set(scanned.map((t) => t.weight))];
  const tags = [...new Set(scanned.flatMap((t) => t.tags))];
  const n = used.takes.length;
  const about = scanned.length ? ` (${langs.join(", ")}; weight ${weights.join("/")}; ${tags.length ? "tags " + tags.join(" ") : "no tags"})` : "";
  return {
    text: `${fell ? `falls back to ${fell}: ` : ""}${n} take${n === 1 ? "" : "s"}${about}`,
    line: used.id,
    takes: used.takes,
  };
}

export function renderGraph(play, rules, pack, lit, lines) {
  const PX = 150, PW = 200, BX = PX + PW + 70, BW = 760, PH = 28, BH = 52;
  const parts = [];
  // Phases, a region at a time.
  const regions = [...new Set(play.phases.map((p) => p.region))];
  const at = {};
  let y = 10;
  for (const r of regions) {
    if (regions.length > 1) { parts.push(`<text x="${PX}" y="${y + 10}" class="lanelabel">${esc(r)}</text>`); y += 16; }
    for (const p of play.phases.filter((p) => p.region === r)) {
      at[p.id] = y + PH / 2;
      const on = lit.phases.has(p.id);
      parts.push(`<g class="graph-node${on ? " lit" : ""}${p.proposed ? " proposed" : ""}"><rect x="${PX}" y="${y}" width="${PW}" height="${PH}" rx="5"/><text x="${PX + 8}" y="${y + 18}">${esc(fit(p.title, PW - 12))}</text><title>${esc(p.id)}</title></g>`);
      y += PH + 10;
    }
    y += 14;
  }
  const phasesEnd = y;
  // Edges between phases: arcs to the left of the column.
  const edges = [];
  for (const e of play.edges) {
    const y1 = at[e.from], y2 = at[e.to];
    if (y1 == null || y2 == null) continue;
    const d = Math.min(PX - 8, 16 + Math.abs(y2 - y1) * 0.35);
    const on = lit.phases.has(e.to) && lit.phases.has(e.from);
    edges.push(`<path class="graph-edge${on ? " lit" : ""}" d="M${PX},${y1 - 4}C${PX - d},${y1 - 4} ${PX - d},${y2 + 4} ${PX},${y2 + 4}" marker-end="url(#arrow)"${e.proposed ? ' stroke-dasharray="4 3"' : ""}><title>${esc(e.from)} to ${esc(e.to)}: ${esc(e.when)}</title></path>`);
  }
  // Branches, in the order of their first phase.
  const order = play.phases.map((p) => p.id);
  const branches = [...play.branches].sort((a, b) => order.indexOf(a.phases[0]) - order.indexOf(b.phases[0]));
  let by = 10;
  for (const b of branches) {
    const kind = rules.kinds.find((k) => k.id === b.kind);
    if (!kind) continue;
    const cy = by + BH / 2;
    const on = lit.kind === b.kind;
    for (const ph of b.phases) {
      if (at[ph] == null) continue;
      const litEdge = on && lit.phases.has(ph);
      edges.push(`<path class="graph-edge${litEdge ? " lit" : ""}" d="M${PX + PW},${at[ph]}C${PX + PW + 40},${at[ph]} ${BX - 40},${cy} ${BX},${cy}"${b.proposed ? ' stroke-dasharray="4 3"' : ""}/>`);
    }
    const here = toldIn(rules, kind, play.place);
    const pw = powers(rules, kind);
    const pl = kind.line ? pool(pack, kind.line) : null;
    const l1 = `${kind.id}${b.proposed ? " (proposed)" : ""}: ${b.when}`;
    const l2 = `${kind.class} · ${kind.sense.replace("_", " ")}${kind.order ? ` · order ${kind.order}` : ""} · ${kind.line ? `asks ${kind.line} → ${pl.text}` : "never said itself"}${here ? "" : " · NOT TOLD HERE"}`;
    let l3 = `cuts ${pw.cuts.join(", ") || "nothing"} · waits behind ${pw.waits.join(", ") || "nothing"} · dropped behind ${pw.drops.join(", ") || "nothing"} · cut by ${pw.cutBy.join(", ") || "nothing"}${kind.worth != null ? ` · worth ${kind.worth} s` : ""}${kind.family && rules.cooldowns[kind.family] != null ? ` · cooldown ${rules.cooldowns[kind.family]} s` : ""}${pw.extra.length ? " · " + pw.extra.join("; ") : ""}`;
    if (on && lit.take && pl?.takes) {
      const t = pl.takes[lit.take.take];
      if (t) l3 = `drew take ${lit.take.take + 1} of ${pl.takes.length}: ${t.file || "(no file)"} · ` + l3;
    }
    parts.push(`<g class="graph-node${on ? " lit" : ""}${b.proposed || kind.origin === "draft" ? " proposed" : ""}" data-kind="${esc(b.kind)}"><rect x="${BX}" y="${by}" width="${BW}" height="${BH}" rx="5"${here ? "" : ' opacity="0.45"'}/>
      <text x="${BX + 8}" y="${by + 15}"><tspan class="class-${kind.class}" style="fill:var(--${kind.class})">${esc(fit(l1, BW - 16))}</tspan></text>
      <text x="${BX + 8}" y="${by + 30}" class="small"${pl?.silent ? ' style="fill:var(--dropped)"' : ""}>${esc(fit(l2, BW - 16))}</text>
      <text x="${BX + 8}" y="${by + 44}" class="small" style="fill:var(--muted)">${esc(fit(l3, BW - 16))}</text>
      <title>${esc(l1)}\n${esc(l2)}\n${esc(l3)}</title></g>`);
    by += BH + 8;
  }
  const h = Math.max(phasesEnd, by) + 10;
  const w = BX + BW + 10;
  return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><defs><marker id="arrow" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="6" markerHeight="6" orient="auto"><path d="M0,0L8,4L0,8Z" fill="var(--muted)"/></marker></defs>${edges.join("")}${parts.join("")}</svg>`;
}

// The director's own states, lit as they are at the cursor.
export function renderMachine(mode, fading, waiting) {
  const nodes = {
    quiet: [10, 44, "Quiet"],
    speaking: [130, 44, "Speaking"],
    tail: [250, 44, "Tail"],
    fading: [130, 96, "Fading"],
  };
  const on = (k) => k === mode || (k === "fading" && fading);
  const box = (k) => {
    const [x, y, t] = nodes[k];
    return `<g class="graph-node${on(k) ? " lit" : ""}"><rect x="${x}" y="${y}" width="90" height="24" rx="12"/><text x="${x + 45}" y="${y + 16}" text-anchor="middle">${t}</text></g>`;
  };
  const edge = (d, label, lx, ly) => `<path class="graph-edge" d="${d}" marker-end="url(#arrowm)"/>${label ? `<text x="${lx}" y="${ly}" text-anchor="middle" style="font-size:9px;fill:var(--muted)">${label}</text>` : ""}`;
  return `<svg width="350" height="128" viewBox="0 0 350 128" aria-label="The director's states">
  <defs><marker id="arrowm" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="6" markerHeight="6" orient="auto"><path d="M0,0L8,4L0,8Z" fill="var(--muted)"/></marker></defs>
  ${edge("M100,56L128,56", "said", 114, 50)}
  ${edge("M220,52L248,52", "voiced end", 234, 40)}
  ${edge("M250,62L222,62", "", 0, 0)}
  ${edge("M295,44C295,8 55,8 55,42", "sound ends", 175, 14)}
  ${edge("M160,68L160,94", "cut", 150, 86)}
  ${edge("M190,96L190,70", "new line", 214, 86)}
  ${box("quiet")}${box("speaking")}${box("tail")}${box("fading")}
  ${waiting ? `<text x="175" y="38" text-anchor="middle" class="small" style="fill:var(--sel)">${waiting} waiting</text>` : ""}
  </svg>`;
}
