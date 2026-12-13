// Runs every scenario through the wasm build under Node and compares it
// with the golden traces the native tests check: the same inputs, the
// same trace. From the repository root:
//   node tools/announcer-design/director/compare.mjs
import { readFileSync } from "node:fs";
import { load, compact } from "./core.js";

const root = new URL("../../../", import.meta.url);
const read = (p) => readFileSync(new URL(p, root));
const core = await load(read("target/wasm32-unknown-unknown/release/ddi_director_study.wasm"));
const dir = "tools/announcer-design/director/";
const pack = JSON.parse(read(dir + "golden/pack.json"));
const index = JSON.parse(read(dir + "scenarios/index.json"));
let bad = 0;
for (const { id } of index) {
  const scenario = JSON.parse(read(`${dir}scenarios/${id}.json`));
  // As text: every number exactly as the native run printed it.
  const got = core.runText({ pack, scenario });
  const want = compact(read(`${dir}golden/${id}.json`).toString());
  const ok = got === want;
  if (!ok) bad++;
  console.log(`${ok ? "same" : "DIFFERENT"}  ${id}`);
}
console.log(bad ? `${bad} differ` : `all ${index.length} the same`);
process.exit(bad ? 1 : 0);
