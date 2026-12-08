// Runs `wasm_digests.wasm` (see `wasm_digests.rs`): exits 0 where every
// plan's digest is as `tests/digests.tsv` pins it.
import { readFileSync } from "node:fs";

const [path] = process.argv.slice(2);
const { instance } = await WebAssembly.instantiate(readFileSync(path), {});
const moved = instance.exports.moved() >>> 0;
if (moved === 0) {
  console.log("wasm32-unknown-unknown: every plan's digest as pinned");
} else {
  console.error(
    moved === 0xffffffff
      ? "wasm32-unknown-unknown: not as many plans as pinned"
      : `wasm32-unknown-unknown: ${moved} plans' digests moved`,
  );
  process.exit(1);
}
