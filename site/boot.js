// The page's boot script: the loader's state (the art laid out and fed, the
// bar, the blocked and crashed overlays), the browser checks and Trunk's
// initializer hooks. Minified by `xtask minify-boot` in release builds into
// target/boot/, which index.html inlines (AGENTS.md, "Deployment").
(() => {
  // The page's lines (locales/<tag>/boot.ftl), put in by xtask
  // minify-boot: the shipped languages' tags, English's lines, each
  // language's first lines (those read as the page opens) and the file
  // with the rest of its lines (named by its contents). Every language's
  // lines in the page would not fit its first round trip.
  const BOOT = __DDI_BOOT_LINES__;
  // The language the game will speak, chosen as it chooses it
  // (ddi_l10n::choose): the address's ?lang=, else the settings', else
  // the first of the browser's that a shipped language speaks (the same
  // tag, else the language without its region or script, else any of
  // it), else English. `hash` is the address's, `stored` the settings'
  // text, `browser` the browser's languages, best first, `tags` the
  // languages there are and `shipped` those the browser's may choose.
  // language-choice: begin (xtask's test runs this function on
  // locales/system-language-cases.txt, as ddi-ui's runs the game's)
  const chooseLanguage = (hash, stored, browser, tags, shipped) => {
    const known = (tag) => tags.find((t) => t.toLowerCase() == String(tag).toLowerCase());
    let forced = "";
    for (const m of String(hash).matchAll(/[?&]lang=([^&]*)/g)) forced = m[1];
    if (known(forced)) return known(forced);
    try {
      // Settings stored before the defaults of 2026-11-17 have their
      // language put back to the system's as the game loads them
      // (Settings::defaults_reset_2026_11_17): theirs counts only once
      // marked.
      const settings = JSON.parse(stored || "{}");
      const saved = settings.defaults_reset_2026_11_17 === true && settings.language;
      if (saved && known(saved)) return known(saved);
    } catch (e) {}
    const alias = { tl: "fil", iw: "he", in: "id", no: "nb" };
    const base = (tag) => tag.split("-")[0].toLowerCase();
    for (let tag of browser) {
      tag = String(tag).split(/[.@]/)[0].replace(/_/g, "-").toLowerCase();
      const b = alias[base(tag)] || base(tag);
      tag = b + tag.slice(base(tag).length);
      const found =
        shipped.find((t) => t.toLowerCase() == tag) ||
        shipped.find((t) => t.toLowerCase() == b) ||
        shipped.find((t) => base(t) == b);
      if (found) return found;
    }
    return "en";
  };
  // language-choice: end
  const lang = chooseLanguage(
    location.hash,
    (() => {
      try {
        return localStorage.getItem("ddi.settings.v1");
      } catch (e) {
        return null;
      }
    })(),
    navigator.languages || [navigator.language || ""],
    Object.keys(BOOT.first),
    BOOT.shipped,
  );
  // The language's lines: its first ones, the rest once fetched (below),
  // English's until then and should the fetch fail.
  const lines = Object.assign({}, BOOT.first[lang]);
  const L = (key) => lines[key] || BOOT.en[key];
  document.documentElement.lang = lang;
  const state = {
    progress: 0,
    blocked: null,
    ready: false,
    crashed: false,
  };
  const dom = {
    ready: false,
    shell: null,
    canvas: null,
    blocked: null,
    blockedTitle: null,
    blockedMessage: null,
    blockedHint: null,
  };
  const clamp01 = (value) => Math.min(1, Math.max(0, value));
  const art = () => window.__DDI_ART || null;
  // The art (boot-art.js) laid out with the title and the bar where
  // the start menu's title and first choice land, so that the
  // shell's fade shows the menu in place: the theme's virtual
  // screen (ddi_actor::screen::VirtualScreen: 1280x720 stretched to
  // the window's aspect, fitted to it), the narrow fit of a portrait
  // window (ddi_ui::screens::narrow_fit) and the title menu's layout
  // (ddi_ui::screens::start); the menu's rain in the same layout.
  const ASPECT = 4.990068;
  const fit = () => {
    if (!dom.canvas || !art()) {
      return;
    }
    const W = window.innerWidth, H = window.innerHeight;
    const native = 1280 / 720, aspect = W / H;
    let vw = 1280, vh = 720;
    if (aspect > native) {
      vw = Math.ceil(1280 * aspect / native);
      vw -= vw % 2;
    } else if (aspect < native) {
      vh = Math.ceil(720 * native / aspect);
    }
    const k = Math.min(W / vw, H / vh);
    const ox = (W - vw * k) / 2, oy = (H - vh * k) / 2;
    const narrow = vw < vh;
    const z = narrow ? vw / 480 : 1, lw = narrow ? 480 : vw, lh = vh / z, s = k * z;
    const row = Math.max(52, 44 / s), menu = 4 * (row + 12) - 12;
    const th = Math.min(104, Math.max(24, lh - menu - 36));
    const top = Math.max(8, (lh - menu - th - 20) / 2);
    const w = Math.min(520, lw - 32, th * ASPECT) * s, h = w / ASPECT;
    const mid = ox + lw * s / 2, bw = Math.min(380, lw - 32) * s;
    art().layout({
      canvas: dom.canvas,
      W,
      H,
      dpr: Math.min(window.devicePixelRatio || 1, 2),
      title: { x: mid - w / 2, y: oy + (top + th / 2) * s - h / 2, w, h },
      bar: { x: mid - bw / 2, y: oy + (top + th + 20 + row / 2) * s, w: bw },
      lw,
      lh,
      s,
    });
  };
  const resolveDom = () => {
    if (dom.ready) {
      return dom;
    }
    const shell = document.getElementById("boot-shell");
    if (!shell) {
      return null;
    }
    dom.shell = shell;
    dom.canvas = document.getElementById("boot-canvas");
    if (dom.canvas) {
      dom.canvas.setAttribute("aria-label", L("loading"));
    }
    dom.blocked = document.getElementById("boot-blocked");
    dom.blockedTitle = document.getElementById("boot-blocked-title");
    dom.blockedMessage = document.getElementById("boot-blocked-message");
    dom.blockedHint = document.getElementById("boot-blocked-hint");
    dom.ready = true;
    // The art runs on the wall clock, as the game's title and rain
    // do (ddi_ui::screens::Live, the start menu's background): they
    // carry over the fade, and a reload does not start them over.
    // Reduced motion holds it at zero, as the game does.
    if (dom.canvas && art()) {
      fit();
      window.addEventListener("resize", fit);
      if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
        art().still(true);
      }
    }
    return dom;
  };
  const applyState = () => {
    const root = resolveDom();
    if (!root) {
      return;
    }
    if (art()) {
      art().progress(clamp01(state.progress));
    }
    if (root.shell) {
      if (state.blocked) {
        root.shell.classList.add("is-blocked");
        root.shell.classList.remove("is-loading");
      } else if (!state.ready) {
        root.shell.classList.add("is-loading");
        root.shell.classList.remove("is-blocked");
      }
      if (state.ready) {
        root.shell.classList.add("is-ready");
      }
    }
    if (state.blocked && root.blocked) {
      root.blocked.classList.remove("hidden");
      // The heading says the browser cannot run the game: for what it
      // lacks, not for a crash or a failed download.
      if (root.blockedTitle) {
        root.blockedTitle.textContent = L("blocked");
        root.blockedTitle.hidden = !state.blocked.code.startsWith("no-");
      }
      if (root.blockedMessage) {
        root.blockedMessage.textContent = L(state.blocked.message) || "";
      }
      // What the browser or the game said (untranslated), else a hint.
      if (root.blockedHint) {
        root.blockedHint.textContent =
          state.blocked.detail || (state.blocked.hint && L(state.blocked.hint)) || "";
      }
    }
  };
  // The art stops for good: nothing lays it out again, which would
  // start its frames anew.
  const stopArt = () => {
    window.removeEventListener("resize", fit);
    if (art()) {
      art().stop();
    }
  };
  // The bar never goes back, and an unknown amount keeps it where
  // it is: it starts at the 4% the stylesheet draws it at.
  const setProgress = (value) => {
    if (value == null || value <= state.progress) {
      return;
    }
    state.progress = value;
    applyState();
  };
  // The bar's share for the game's download; the rest is what the
  // game readies before its first screen (the fonts, the device, the
  // screen's textures, its skin and its entrance), reported through
  // setStartProgress as each comes in, so the bar fills as the fade
  // begins. The share is the download's expected time against the
  // rest's, so the bar keeps one pace across both: the link measured
  // as the download goes (counted on at seven tenths: the measure runs
  // high, and a bar short of the mark looks better than one past it),
  // the rest's bytes and own time as the game left them last time
  // (ddi.boot.v1; a guess the first time). Until the link is measured,
  // three fifths; the bar never goes back, so the share is settled
  // over the download's first half, not changed in its second.
  const PLAN_KEY = "ddi.boot.v1";
  const plan = (() => {
    try {
      const [b, c] = String(localStorage.getItem(PLAN_KEY) || "").split(";").map(Number);
      if (b > 0 && c > 0) return [b, c];
    } catch (e) {}
    return [8e6, 1200];
  })();
  let share = 0.6, bandwidth = 0, began = 0, firstLoaded = 0;
  const measure = (loaded, total) => {
    const now = performance.now();
    if (!began) {
      began = now;
      firstLoaded = loaded;
      return;
    }
    const seconds = (now - began) / 1000;
    if (seconds < 0.2 || loaded - firstLoaded < 2e5) return;
    bandwidth = (loaded - firstLoaded) / seconds;
    if (loaded > total / 2) return;
    const counted = bandwidth * 0.7;
    const download = total / counted, rest = plan[0] / counted + plan[1] / 1000;
    share = Math.min(0.9, Math.max(0.2, download / (download + rest)));
  };
  const setDownloadProgress = (ratio, loaded, total) => {
    if (ratio != null && total > 0) measure(loaded, total);
    setProgress(ratio == null ? null : clamp01(ratio) * share);
  };
  const setStartProgress = (ratio) => {
    setProgress(share + clamp01(ratio) * (1 - share));
  };
  // The game's own error reports (`ddi_room::error_report`; the game's
  // are `crates/web/src/errors.rs`'s): a trap and the page unable to start
  // the game, as a kind and a fixed word, never the browser's text; none
  // where Options → Data and privacy → Send error reports is Off or the
  // browser sends Global Privacy Control; one of each and five in all a
  // session, shared with the game's (sessionStorage's ddi.errors.v1).
  const report = (kind, msg) => {
    try {
      if (navigator.globalPrivacyControl === true || !navigator.sendBeacon) return;
      if (JSON.parse(localStorage.getItem("ddi.settings.v1") || "{}").error_reports === false) return;
      const key = "ddi.errors.v1";
      const seen = JSON.parse(sessionStorage.getItem(key) || "{}").seen || [];
      const id = kind + ":" + msg;
      if (seen.length >= 5 || seen.includes(id)) return;
      seen.push(id);
      sessionStorage.setItem(key, JSON.stringify({ seen }));
      const hash = location.hash;
      const first = hash.replace(/^#\/?/, "").split(/[/?&]/)[0];
      const route = !first ? "start"
        : /^(select|play|options|edit|room)$/.test(first) ? first
        : first !== "mp" ? "other"
        : /^#\/mp\/(watch|audience)\//.test(hash) ? "watch" : "room";
      const body = { s: 1, kind, route };
      if (msg) body.msg = msg;
      navigator.sendBeacon(
        (window.__DDI_API_URL || "api").replace(/\/$/, "") + "/stats/error",
        JSON.stringify(body)
      );
    } catch (e) {}
  };
  const trapWord = (message) =>
    /unreachable/i.test(message) ? "unreachable"
    : /out of bounds/i.test(message) ? "out_of_bounds"
    : /call_indirect|indirect call/i.test(message) ? "call_indirect"
    : "other";
  // The box shows: `code` what for, `message` and `hint` the keys of its
  // lines, `detail` what the browser said, shown in place of the hint.
  const fail = (code, message, hint, detail) => {
    report("boot_" + String(code).replace(/-/g, "_"), "");
    state.blocked = { code: code || "blocked", message, hint, detail };
    applyState();
    stopArt();
  };
  const CRASH_RELOADS_KEY = "ddi.crash.reloads";
  const CRASH_MAX_RELOADS = 2;
  const CRASH_WINDOW_MS = 60000;
  const CRASH_COUNTER_RESET_MS = 30000;
  const readCrashReloads = () => {
    try {
      const raw = window.sessionStorage?.getItem(CRASH_RELOADS_KEY);
      if (!raw) {
        return null;
      }
      const parsed = JSON.parse(raw);
      if (
        typeof parsed.count !== "number" ||
        typeof parsed.firstTs !== "number"
      ) {
        return null;
      }
      return parsed;
    } catch (err) {
      return null;
    }
  };
  const writeCrashReloads = (value) => {
    try {
      window.sessionStorage?.setItem(
        CRASH_RELOADS_KEY,
        JSON.stringify(value)
      );
    } catch (err) {}
  };
  const clearCrashReloads = () => {
    try {
      window.sessionStorage?.removeItem(CRASH_RELOADS_KEY);
    } catch (err) {}
  };
  // The game is ready: the bar fills its last stretch, then the shell
  // fades (the game draws on under it, its screens coming in as the
  // fade begins: the ms until then are returned); the art stops once
  // the shell has faded.
  const ready = () => {
    state.ready = true;
    const fill = art() ? art().finish() : 0;
    window.setTimeout(applyState, fill);
    window.setTimeout(stopArt, fill + 400);
    // A session that stays healthy for a while earns fresh crash-reload
    // budget; a boot-loop burns through it and lands on the overlay.
    window.setTimeout(clearCrashReloads, CRASH_COUNTER_RESET_MS);
    return fill;
  };
  // The art's canvas, as large as the window, let go: the game says when
  // (crates/web/src/boot.rs, `drawn`), once the shell has faded out.
  const letGo = () => {
    stopArt();
    dom.canvas.width = dom.canvas.height = 0;
  };
  // `message` and `hint` the keys of its lines, `detail` the error's
  // own words.
  const showCrashOverlay = (message, hint, detail) => {
    state.ready = false;
    state.blocked = { code: "crashed", message, hint, detail };
    const root = resolveDom();
    if (root && root.shell) {
      // applyState never removes is-ready, and is-ready keeps the
      // shell invisible and click-through; drop it explicitly so the
      // overlay shows and blocks input into the dead app.
      root.shell.classList.remove("is-ready");
    }
    applyState();
    stopArt();
  };
  // A crashed wasm instance cannot be resumed; recovery is teardown +
  // reload. Reload automatically a couple of times, then fall back to
  // a manual prompt so a crash-on-boot cannot loop forever.
  const crash = (message) => {
    if (state.crashed) {
      return;
    }
    state.crashed = true;
    window.__DDI_CRASHED = true;
    const detail = typeof message === "string" && message ? message : null;
    const now = Date.now();
    let reloads = readCrashReloads();
    if (!reloads || now - reloads.firstTs > CRASH_WINDOW_MS) {
      reloads = { count: 0, firstTs: now };
    }
    if (reloads.count < CRASH_MAX_RELOADS) {
      reloads.count += 1;
      writeCrashReloads(reloads);
      showCrashOverlay("reloading", "crashed", detail);
      window.setTimeout(() => window.location.reload(), 300);
    } else {
      showCrashOverlay("reload", "crashed", detail);
    }
  };
  // Catches raw wasm traps (RuntimeError: unreachable / index out of
  // bounds / …) that escape without going through the Rust panic hook.
  window.addEventListener("error", (event) => {
    const err = event.error;
    const message = event.message || "";
    const isTrap =
      (typeof WebAssembly === "object" &&
        err instanceof WebAssembly.RuntimeError) ||
      /RuntimeError.*(unreachable|index out of bounds|call_indirect)/i.test(
        message
      );
    if (isTrap) {
      // A panic said so already (the game's hook, then this trap).
      if (!state.crashed) report("wasm_trap", trapWord(message));
      crash(message);
    }
  });
  window.addEventListener("unhandledrejection", (event) => {
    const reason = event.reason;
    if (
      typeof WebAssembly === "object" &&
      reason instanceof WebAssembly.RuntimeError
    ) {
      if (!state.crashed) report("wasm_trap", trapWord(String(reason.message)));
      crash(String(reason && reason.message ? reason.message : reason));
    }
  });
  window.__DDI_BOOT = {
    // The link as the download measured it, bytes a second (0: not yet),
    // and the download's share of the bar (for the verify skill).
    get bandwidth() {
      return bandwidth;
    },
    get share() {
      return share;
    },
    setProgress,
    setStartProgress,
    fail,
    ready,
    letGo,
    crash,
  };
  // The rest of the language's lines, asked for at once (a small file):
  // in long before a box is likely to show, which says them as they come.
  if (BOOT.files[lang] && typeof window.fetch === "function") {
    fetch(BOOT.files[lang])
      .then((response) => (response.ok ? response.json() : {}))
      .then((rest) => {
        Object.assign(lines, rest);
        applyState();
      }, () => {});
  }
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", applyState, { once: true });
  } else {
    applyState();
  }
  // What the browser lacks, its code the key of its line, and the hint's
  // key.
  const lacks = (code, hint) => ({ ok: false, code, hint });
  const checkCompatibility = () => {
    if (typeof WebAssembly !== "object") {
      return lacks("no-wasm", "update");
    }
    // The game is built with wasm SIMD (.cargo/config.toml): a v128 const.
    if (!WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11]))) {
      return lacks("no-wasm-simd", "update-simd");
    }
    if (typeof window.fetch !== "function" || typeof Promise !== "function") {
      return lacks("no-fetch", "update");
    }
    if (typeof window.TextDecoder !== "function") {
      return lacks("no-textdecoder", "update");
    }
    if (typeof window.requestAnimationFrame !== "function") {
      return lacks("no-raf", "update");
    }
    if (typeof window.PointerEvent !== "function") {
      return lacks("no-pointer", "update");
    }
    if (
      typeof window.AudioContext !== "function" &&
      typeof window.webkitAudioContext !== "function"
    ) {
      return lacks("no-audio", "update");
    }
    return { ok: true };
  };
  const normalizeProgress = (progress, fallbackTotal) => {
    if (typeof progress === "number") {
      return { loaded: progress, total: fallbackTotal || 0 };
    }
    if (!progress || typeof progress !== "object") {
      return null;
    }
    const loaded =
      progress.loaded ??
      progress.current ??
      progress.received ??
      progress.bytes ??
      progress.position;
    const total =
      progress.total ??
      progress.size ??
      progress.length ??
      progress.expected;
    if (typeof loaded !== "number" || typeof total !== "number") {
      return null;
    }
    return { loaded, total };
  };
  window.__DDI_TRUNK_INIT = () => {
    let downloadCompleted = false;
    return {
      onStart: () => {
        const compat = checkCompatibility();
        if (!compat.ok) {
          fail(compat.code, compat.code, compat.hint);
          throw new Error(compat.code || "incompatible");
        }
        setProgress(0);
      },
      onProgress: (...args) => {
        const [first, second] = args;
        let progress = null;
        if (typeof first === "number" && typeof second === "number") {
          progress = { loaded: first, total: second };
        } else {
          progress = normalizeProgress(first, second);
        }
        if (progress && progress.total > 0) {
          const ratio = progress.loaded / progress.total;
          setDownloadProgress(ratio, progress.loaded, progress.total);
          if (!downloadCompleted && ratio >= 1) {
            downloadCompleted = true;
          }
        } else {
          setDownloadProgress(null);
        }
      },
      onComplete: () => {
        if (!downloadCompleted) {
          downloadCompleted = true;
          setDownloadProgress(1);
        }
      },
      onSuccess: () => {},
      onFailure: (error) => {
        const detail =
          error && typeof error.message === "string" && error.message
            ? error.message
            : null;
        fail("init-failed", "start-failed", "init-failed", detail);
      },
    };
  };
})();
