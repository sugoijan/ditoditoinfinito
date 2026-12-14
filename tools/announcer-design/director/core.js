// The study's core: the director and the pack reader, compiled to wasm
// from Rust (tools/announcer-design/director/study), called with JSON.
// Nothing here decides anything: every rule is the wasm's.

export async function load(bytes) {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const x = instance.exports;
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const call = (name, input) => {
    const data = enc.encode(input === undefined ? "" : JSON.stringify(input));
    const ptr = x.study_alloc(data.length);
    new Uint8Array(x.memory.buffer, ptr, data.length).set(data);
    const len = x[name]();
    const out = dec.decode(new Uint8Array(x.memory.buffer, x.study_out(), len));
    const value = JSON.parse(out);
    if (value && value.error) throw new Error(`${name}: ${value.error}`);
    return { value, text: out };
  };
  return {
    defaults: () => call("study_defaults").value,
    run: (input) => call("study_run", input).value,
    runText: (input) => call("study_run", input).text,
    scan: (input) => call("study_scan", input).value,
    // Every line's sheet, the rules in sentences, the open choices.
    sheets: (input) => call("study_sheets", input).value,
    pack: (input) => call("study_pack", input).value,
    // The game's own voiced length of a decoded sound (voice-tail-v0).
    voiced(channels, rate) {
      const frames = channels[0] ? channels[0].length : 0;
      const ptr = x.study_alloc_f32(frames * channels.length);
      const view = new Float32Array(x.memory.buffer, ptr, frames * channels.length);
      channels.forEach((c, i) => view.set(c, i * frames));
      return x.study_voiced(frames, channels.length, rate);
    },
  };
}

// Deep equality of two parsed JSON values.
export function same(a, b) {
  if (a === b) return true;
  if (typeof a !== typeof b || a === null || b === null || typeof a !== "object") return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const ka = Object.keys(a), kb = Object.keys(b);
  if (ka.length !== kb.length) return false;
  return ka.every((k) => same(a[k], b[k]));
}

// JSON text without the white space outside its strings: a golden file
// as the wasm prints it.
export function compact(text) {
  let out = "", inString = false, escaped = false;
  for (const c of text) {
    if (inString) {
      out += c;
      if (escaped) escaped = false;
      else if (c === "\\") escaped = true;
      else if (c === '"') inString = false;
    } else if (c === '"') { inString = true; out += c; }
    else if (!" \n\r\t".includes(c)) out += c;
  }
  return out;
}
