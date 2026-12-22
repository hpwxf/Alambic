// The simulator's page (journal/D-064): the panel, the inputs and the
// outputs. The module runs in the audio worklet; this script only sends it
// gestures and draws what it sends back.

const $ = (id) => document.getElementById(id);

/** Where the page keeps what survives a reload. */
const STORE = {
  settings: "alambic.sim.settings",
  patches: "alambic.sim.patches",
  config: "alambic.sim.config",
};

/**
 * The module's CV input range, in millivolts, `{ min, max }`: given by the
 * module when it starts (`oc_sim_cv_min`, `oc_sim_cv_max`), null before.
 */
let cvRange = null;

/**
 * Where `oc_sim_status`'s block holds the applet with the focus, by its index
 * in the module's list of applets; the module's `STATUS_APP`.
 */
const STATUS_APP = 18;
/** Where it says whether the app menu is open, 1 or 0; the module's `STATUS_MENU`. */
const STATUS_MENU = 19;

/** Scope colours by output, on a dark background. */
const TRACE = ["#7fd1ff", "#ffb86b", "#9be38f", "#e59bff"];

/** Shapes of an LFO, in the module's numbering. */
const SHAPES = ["sine", "triangle", "saw", "square", "random"];

/** Routes of an output, in the module's numbering. */
const ROUTES = ["off", "left", "right", "both"];

/**
 * Spans a scope offers, in milliseconds: the short ones for a tone, the long
 * ones for an LFO or an envelope (the module's `SCOPE_MAX_MILLIS` at most).
 */
const SPANS = [10, 25, 50, 100, 250, 500, 1000, 2000, 5000, 10000];

/** What the page remembers of its own controls. */
const DEFAULT_CONFIG = {
  gain: 500,
  routes: [1, 2, 0, 0],
  scopeSpans: [10, 10, 10, 10],
  layout: "azerty",
  cv: [0, 1, 2, 3].map(() => ({ mode: "hand", millivolts: 0, shape: 0, hertz: 1, amplitude: 1, offset: 0 })),
  triggers: [0, 1, 2, 3].map(() => ({ mode: "hand", bpm: 120, width: 10 })),
};

let config = loadConfig();
let context = null;
let node = null;
let running = false;
/** The module crashed: gestures are dropped until a boot. */
let stopped = false;
let recording = false;
/**
 * The demo playing, `{ entry, patches }`, or null. Its patches stay in this
 * session: they never replace the ones this browser keeps.
 */
let demo = null;
/** The demos the page offers, from `demos/index.json`. */
let demos = [];
/**
 * Each applet's guide by its index, `{ name, path }` under `guides/`, from
 * `guides/index.json`; built with the page (journal/D-064).
 */
let guides = new Map();
/** The list of guides under `guides/`, shown while the app menu is open. */
let guideList = null;
/** What the panel shows: an applet's index, "menu" for the list, null for none yet. */
let guideShown = null;
/**
 * The pages the reader left by a link in the panel, the last on top: the
 * panel's own history, which its Back button walks. The frame never adds a
 * step to the page's history, so the browser's back button cannot walk out
 * of the simulator through the guides.
 */
let guideHistory = [];
/** The pages of the panel already wired, so that none is wired twice. */
const guideWired = new WeakSet();
/** What `images` replies are for: a download. */
let pendingDownload = null;

// ---------------------------------------------------------------- storage

function loadConfig() {
  try {
    const saved = JSON.parse(localStorage.getItem(STORE.config) || "null");
    if (!saved) return structuredClone(DEFAULT_CONFIG);
    // The one span all the scopes shared, in samples, before each had its own.
    delete saved.scopeWindow;
    return { ...structuredClone(DEFAULT_CONFIG), ...saved };
  } catch (_) {
    return structuredClone(DEFAULT_CONFIG);
  }
}

function saveConfig() {
  try {
    localStorage.setItem(STORE.config, JSON.stringify(config));
  } catch (_) {
    // Private browsing or a full store: the controls simply do not persist.
  }
}

function toBase64(bytes) {
  let text = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(text);
}

function fromBase64(text) {
  const raw = atob(text);
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  return bytes;
}

/** A flash image kept in this browser, as an ArrayBuffer, or null. */
function storedImage(kind) {
  try {
    const text = localStorage.getItem(STORE[kind]);
    return text ? fromBase64(text).buffer : null;
  } catch (_) {
    return null;
  }
}

function storeImage(kind, bytes) {
  try {
    if (bytes) localStorage.setItem(STORE[kind], toBase64(new Uint8Array(bytes)));
    else localStorage.removeItem(STORE[kind]);
    return true;
  } catch (error) {
    showBanner(`The ${kind} could not be kept in this browser: ${error.message}`);
    return false;
  }
}

function download(name, bytes, type = "application/octet-stream") {
  const url = URL.createObjectURL(new Blob([bytes], { type }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

// ---------------------------------------------------------------- worklet

/**
 * The page's audio context, its session declared as playback first: iOS
 * otherwise treats Web Audio as ambient sound, which the ring/silent switch
 * mutes on the built-in speaker (headphones still play). Browsers without
 * the Audio Session API ignore the line.
 */
function newContext() {
  if (navigator.audioSession) navigator.audioSession.type = "playback";
  return new AudioContext({ latencyHint: "interactive" });
}

function send(message) {
  if (!node || (stopped && message.op !== "boot")) return;
  node.port.postMessage(message);
}

async function powerOn() {
  $("power").disabled = true;
  $("status").textContent = "starting…";
  try {
    context = context || newContext();
    const [wasm] = await Promise.all([
      fetch(new URL("./oc_websim.wasm", import.meta.url)).then((response) => {
        if (!response.ok) throw new Error(`the module did not load (${response.status})`);
        return response.arrayBuffer();
      }),
      context.audioWorklet.addModule(new URL("./worklet.js", import.meta.url)),
    ]);
    node = new AudioWorkletNode(context, "alambic", {
      numberOfInputs: 0,
      numberOfOutputs: 1,
      outputChannelCount: [2],
      processorOptions: { wasm },
    });
    node.port.onmessage = (event) => receive(event.data);
    node.connect(context.destination);
    boot();
  } catch (error) {
    showBanner(`The simulator could not start: ${error.message}`);
    $("power").disabled = false;
    $("status").textContent = "off";
  }
}

/** Starts a fresh module, with the images this browser keeps. */
function boot() {
  if (recording) {
    // The new module starts at rest: the session recorded so far is
    // downloaded first, while the old one still holds it.
    if (running) send({ op: "record", on: false });
    setRecording(false, running ? "the module restarted: the session so far was downloaded"
      : "the module stopped: the recording was lost");
  }
  // No recording can start before the new module is ready: a `record`
  // queued for it would record while the button, reset at `ready`, said not.
  $("record").disabled = true;
  stopped = false;
  setPanel(true);
  const patches = demo ? demo.patches.slice(0) : storedImage("patches");
  send({ op: "boot", settings: storedImage("settings"), patches });
}

/** The record button and its status, recording or not. */
function setRecording(on, note = "") {
  recording = on;
  $("record").textContent = on ? "Stop and download" : "Record";
  $("record-status").textContent = on ? "recording…" : note;
}

/** The faceplate usable, or greyed while the module is stopped. */
function setPanel(on) {
  document.querySelector(".faceplate").classList.toggle("stopped", !on);
}

/** Sends every control's state: after each boot. */
function sendConfig() {
  send({ op: "gain", permille: config.gain });
  config.scopeSpans.forEach((millis, output) => send({ op: "scope", output, millis }));
  config.routes.forEach((route, output) => send({ op: "route", output, route }));
  config.cv.forEach((_, channel) => sendCv(channel));
  config.triggers.forEach((_, channel) => sendTrigger(channel));
}

function sendCv(channel) {
  const cv = config.cv[channel];
  if (cv.mode === "lfo") {
    send({
      op: "cvLfo", channel, shape: cv.shape,
      millihertz: Math.round(Math.max(0, cv.hertz) * 1000),
      amplitude: Math.round(cv.amplitude * 1000),
      offset: Math.round(cv.offset * 1000),
    });
  } else {
    send({ op: "cvHand", channel, millivolts: cv.millivolts });
  }
}

function sendTrigger(channel) {
  const trigger = config.triggers[channel];
  if (trigger.mode === "clock") {
    send({
      op: "triggerClock", channel,
      decibpm: Math.round(Math.max(0, trigger.bpm) * 10),
      width: Math.round(Math.min(100, Math.max(0, trigger.width))),
    });
  } else {
    send({ op: "triggerHand", channel });
  }
}

const KEEP_VERDICT = {
  settings: { 0: null, 1: null, 2: "the settings kept here were unreadable: defaults apply", 3: "the calibration kept here was implausible: the factory one applies", [-1]: "that file is not a settings image" },
  patches: { 0: null, 1: null, 2: "the patches kept here were unreadable", 3: "the last patch kept here is another version's: the module starts empty, the patch stays in its slot as ????", [-1]: "that file is neither a patches image nor a patch file (TOML in UTF-8)" },
};

function receive(message) {
  switch (message.type) {
    case "ready":
      running = true;
      // A crash of the previous instance may arrive after this boot was
      // sent: the new one takes gestures all the same.
      stopped = false;
      setPanel(true);
      // A new module records nothing, whatever the page was doing.
      if (recording) setRecording(false);
      setCvRange(message.cvRange);
      hideBanner();
      for (const kind of ["settings", "patches"]) {
        const problem = KEEP_VERDICT[kind][message.kept[kind]];
        if (problem) showBanner(problem);
      }
      sendConfig();
      setRunningControls(true);
      $("status").textContent = `${message.rate} Hz`;
      break;
    case "view":
      drawView(message);
      if (message.signals) {
        lightMap(message.signals);
        stepGrid(message.signals);
      }
      if (message.settings) storeImage("settings", message.settings);
      if (message.patches) {
        if (demo) demo.patches = message.patches.buffer;
        else storeImage("patches", message.patches);
      }
      if (message.note) $("note").textContent = new TextDecoder().decode(message.note);
      break;
    case "images":
      if (pendingDownload === "settings") {
        if (message.settings.length) download("alambic-settings.bin", message.settings);
        else showBanner("No settings yet: the module keeps none until SAVE.");
      } else if (pendingDownload === "patches") {
        download("alambic-patches.bin", message.patches);
      }
      pendingDownload = null;
      break;
    case "loaded": {
      const problem = KEEP_VERDICT[message.kind][message.result];
      if (message.result === -1) {
        showBanner(problem);
      } else {
        if (message.kind === "patches") leaveDemo();
        storeImage(message.kind, message.bytes);
        $("note").textContent = `${message.kind} loaded`;
        if (problem) showBanner(problem);
      }
      break;
    }
    case "map": {
      const text = new TextDecoder().decode(message.bytes);
      if (mapWanted.draw) drawMap(text);
      if (mapWanted.grid) followRhythms(text);
      mapWanted.draw = false;
      mapWanted.grid = false;
      break;
    }
    case "patchFileLoaded": {
      const note = new TextDecoder().decode(message.note);
      const said = `${PATCH_FILE_VERDICT[message.result] ?? "patch file: unknown result"} ${note}`.trim();
      $("note").textContent = said;
      if (message.result < 0) showBanner(said);
      // A map drawn and a grid followed show the patch that was: both
      // follow the one loaded.
      if (message.result >= 0 && !$("map").hidden) mapWanted.draw = true;
      if (message.result >= 0 && grid.rows.length) mapWanted.grid = true;
      if (mapWanted.draw || mapWanted.grid) send({ op: "map" });
      break;
    }
    case "scenario":
      if (message.bytes.length) download("session.scn", message.bytes, "text/plain");
      else $("record-status").textContent = "the module was not recording: nothing to download";
      break;
    case "crash": {
      running = false;
      stopped = true;
      releaseAll();
      setPanel(false);
      if (recording) setRecording(false, "the module stopped: the recording was lost");
      setRunningControls(false);
      $("restart").disabled = false;
      const panic = new TextDecoder().decode(message.panic);
      showBanner(`The module stopped: ${panic || message.error}. Restart it to go on.`);
      $("status").textContent = "stopped";
      break;
    }
    default:
      break;
  }
}

function setRunningControls(on) {
  for (const id of ["pause", "restart", "export-settings", "export-patches",
    "import-settings", "import-patches", "forget", "record", "map-draw", "grid-follow"]) {
    $(id).disabled = !on;
  }
  $("power").hidden = on || node !== null;
}

/**
 * Mermaid, which draws the patch map (journal/D-064): loaded from the CDN
 * the first time a map is drawn, at the version pinned here and checked
 * against its digest, so that a changed file is refused rather than run.
 */
const MERMAID_URL = "https://cdn.jsdelivr.net/npm/mermaid@13.0.0/dist/mermaid.min.js";
const MERMAID_INTEGRITY = "sha384-TxQHtmX41zT7+Usuq2Lc2q3Scx8O5jnvSSzQp9Gc4i6ikEsihcZ8gi3eLehP3b5F";
let mermaidLoad = null;
let mapText = "";
let mapRenders = 0;
/**
 * What the drawn map lights, read off its text: each edge's drawing and the
 * place in the signals block of the source it carries; each node that is a
 * source or an output jack, with its source's place.
 */
let mapLights = { edges: [], nodes: [] };
/** Sources in `oc_sim_signals`' block (`crates/oc-websim/src/signals.rs`). */
const SIGNAL_SOURCES = 86;
/** The parts of a bar a place in it counts. */
const BAR_PARTS = 65536;
/** Where the block holds the bar's place, then the rises placed in it. */
const SIGNAL_BAR_AT = 2 * SIGNAL_SOURCES;
/** What a click of *Draw the patch* or *Follow* waits the map's text for. */
const mapWanted = { draw: false, grid: false };
/** How long a rise keeps an edge or a node flashing, in milliseconds. */
const FLASH_MS = 120;
/** The level that lights an edge fully, in millivolts: a gate's. */
const FULL_MV = 5000;

function loadMermaid() {
  if (!mermaidLoad) {
    mermaidLoad = new Promise((resolve, reject) => {
      const script = document.createElement("script");
      script.src = MERMAID_URL;
      script.integrity = MERMAID_INTEGRITY;
      script.crossOrigin = "anonymous";
      script.onload = () => {
        globalThis.mermaid.initialize({
          startOnLoad: false,
          securityLevel: "strict",
          // Wide enough that a cell's line of two settings is never folded.
          flowchart: { wrappingWidth: 400 },
        });
        resolve(globalThis.mermaid);
      };
      script.onerror = () => {
        // Let a later draw try again: the network may come back.
        mermaidLoad = null;
        script.remove();
        reject(new Error("Mermaid could not be loaded from jsDelivr"));
      };
      document.head.append(script);
    });
  }
  return mermaidLoad;
}

/**
 * The edges and nodes of the drawn map to light, from the comments the map
 * carries: `%% source e3 1:TRG2` names the source of edge `e3` as the patch
 * file does, `%% signal 1:TRG2 14` its place in the signals block.
 */
function readLights(text, map) {
  const places = new Map();
  const sources = new Map();
  const ends = new Map();
  let beat;
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    let match = line.match(/^%% signal (\S+) (\d+)$/);
    if (match) places.set(match[1], Number(match[2]));
    match = line.match(/^%% beat (\d+)$/);
    if (match) beat = Number(match[1]);
    match = line.match(/^%% source (e\d+) (\S+)$/);
    if (match) sources.set(match[1], match[2]);
    // `S1 e0@-->|"x4 → CLOCK"| S2`: the last word is the node reached.
    match = line.match(/^(\S+) (e\d+)@.* (\S+)$/);
    if (match) ends.set(match[2], { from: match[1], to: match[3] });
  }
  const edges = [];
  const nodes = new Map();
  for (const [id, source] of sources) {
    const place = places.get(source);
    const group = map.querySelector(`g.edge[data-id="${id}"]`);
    if (place === undefined || !group) continue;
    const path = group.querySelector("path:not(.marker)");
    edges.push({ group, path, place, flashUntil: 0 });
    const end = ends.get(id);
    if (!end) continue;
    // A source's own node, or the output jack an edge reaches; the clock
    // flashes on its beat, below, whatever ratio its first edge reads.
    const lit = /^(G\d+|CV\d|TR\d)$/.test(end.from) ? end.from
      : end.to.startsWith("OUT_") ? end.to : null;
    if (lit && !nodes.has(lit)) {
      const node = map.querySelector(`g.node[data-id="${lit}"]`);
      if (node) nodes.set(lit, { group: node, place, flashUntil: 0 });
    }
  }
  const clock = map.querySelector('g.node[data-id="CLK"]');
  if (clock && beat !== undefined) nodes.set("CLK", { group: clock, place: beat, flashUntil: 0 });
  return { edges, nodes: [...nodes.values()] };
}

/** Lights the drawn map with the levels and rises the module sent. */
function lightMap(signals) {
  if (!mapLights.edges.length || !$("map-live").checked) return;
  const sources = SIGNAL_SOURCES;
  const now = performance.now();
  const light = (item) => {
    const level = Math.min(1, Math.abs(signals[item.place]) / FULL_MV);
    if (signals[sources + item.place] > 0) item.flashUntil = now + FLASH_MS;
    const flashing = now < item.flashUntil;
    item.group.classList.toggle("flash", flashing);
    return flashing ? 1 : level;
  };
  for (const edge of mapLights.edges) {
    const level = light(edge);
    if (edge.path) edge.path.style.strokeOpacity = String(0.3 + 0.7 * level);
  }
  for (const node of mapLights.nodes) {
    const level = light(node);
    node.group.style.filter = level > 0.05
      ? `drop-shadow(0 0 ${Math.round(2 + 8 * level)}px rgba(243, 156, 18, ${0.4 + 0.6 * level}))`
      : "";
  }
}

/** Puts the drawn map back at rest, unlit. */
function unlightMap() {
  for (const item of [...mapLights.edges, ...mapLights.nodes]) {
    item.group.classList.remove("flash");
    item.group.style.filter = "";
    if (item.path) item.path.style.strokeOpacity = "";
  }
}

/**
 * The rhythm grid: a row per source a trigger input of the patch reads,
 * each rise placed in the bar where it fell; the bar before stays ghosted
 * until the playhead passes it.
 */
const grid = { rows: [], last: -1 };
/** Beats in the grid's bar, as the module places the rises in it. */
const BEATS_A_BAR = 4;
/** Steps of the grid's bar: a sixteenth each. */
const GRID_STEPS = 4 * BEATS_A_BAR;
/** The rows' colours by kind of source, on the map's own palette. */
const GRID_COLOURS = { clock: "#1e8449", port: "#2471a3", cell: "#b9770e", jack: "#555555" };

/** A row's label and kind, from its source as the patch file names it. */
function gridRow(source, place) {
  let match = source.match(/^CLK(.*)$/i);
  if (match) return { label: `CLK ${match[1] || "x1"}`, kind: "clock", place };
  if (source === "RST") return { label: "RST", kind: "clock", place };
  match = source.match(/^(\d+):(.+)$/);
  if (match) return { label: `@${match[1]} ${match[2]}`, kind: "port", place };
  if (/^G\d+$/.test(source)) return { label: source, kind: "cell", place };
  return { label: source, kind: "jack", place };
}

/**
 * Starts the grid on the sources the trigger inputs of `text`'s map read:
 * the edges it says are read as triggers (`%% trigger e3`), a row per
 * signal however many edges carry it, or name it (`CLK` and `CLKx1`).
 */
function followRhythms(text) {
  const places = new Map();
  const sources = new Map();
  const triggers = new Set();
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    let match = line.match(/^%% signal (\S+) (\d+)$/);
    if (match) places.set(match[1], Number(match[2]));
    match = line.match(/^%% source (e\d+) (\S+)$/);
    if (match) sources.set(match[1], match[2]);
    match = line.match(/^%% trigger (e\d+)$/);
    if (match) triggers.add(match[1]);
  }
  const rows = new Map();
  for (const edge of triggers) {
    const source = sources.get(edge);
    const place = places.get(source);
    if (place !== undefined && !rows.has(place)) rows.set(place, gridRow(source, place));
  }
  const order = { clock: 0, port: 1, cell: 2, jack: 3 };
  grid.rows = [...rows.values()]
    .map((row) => ({ ...row, now: [], before: [] }))
    .sort((a, b) => order[a.kind] - order[b.kind] || a.label.localeCompare(b.label));
  grid.last = -1;
  const canvas = $("grid");
  canvas.hidden = grid.rows.length === 0;
  $("grid-follow").textContent = grid.rows.length ? "Stop following" : "Follow the rhythms";
  $("grid-status").textContent = grid.rows.length || !text
    ? "" : "no trigger input reads a rhythm in this patch";
  if (!text) $("grid-status").textContent = "the module did not answer";
  if (grid.rows.length) drawGrid(-1);
}

function stopRhythms() {
  grid.rows = [];
  $("grid").hidden = true;
  $("grid-follow").textContent = "Follow the rhythms";
}

/** A new bar: what was placed becomes the ghost, the bar starts empty. */
function turnBar() {
  for (const row of grid.rows) {
    row.before = row.now;
    row.now = [];
  }
}

/** Places the rises the module sent, then draws the bar. */
function stepGrid(signals) {
  if (!grid.rows.length) return;
  const count = signals[SIGNAL_BAR_AT + 1];
  for (let i = 0; i < count; i += 1) {
    const place = signals[SIGNAL_BAR_AT + 2 + 2 * i];
    const at = signals[SIGNAL_BAR_AT + 3 + 2 * i];
    if (at < grid.last) turnBar();
    grid.last = at;
    for (const row of grid.rows) if (row.place === place) row.now.push(at);
  }
  const bar = signals[SIGNAL_BAR_AT];
  if (bar >= 0 && bar < grid.last) turnBar();
  if (bar >= 0) grid.last = bar;
  drawGrid(bar);
}

/** Draws the grid, its playhead at `bar` (-1 while the clock stands). */
function drawGrid(bar) {
  const canvas = $("grid");
  const ratio = window.devicePixelRatio || 1;
  const width = canvas.clientWidth || 720;
  const rowHeight = 22;
  const labelWidth = 96;
  const height = rowHeight * grid.rows.length + 8;
  if (canvas.width !== Math.round(width * ratio) || canvas.height !== Math.round(height * ratio)) {
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    canvas.style.height = `${height}px`;
  }
  const draw = canvas.getContext("2d");
  draw.setTransform(ratio, 0, 0, ratio, 0, 0);
  draw.fillStyle = "#ffffff";
  draw.fillRect(0, 0, width, height);
  const span = width - labelWidth - 8;
  const step = span / GRID_STEPS;
  const x = (at) => labelWidth + (at / BAR_PARTS) * span;
  for (let s = 0; s <= GRID_STEPS; s += 1) {
    draw.fillStyle = s % (GRID_STEPS / BEATS_A_BAR) === 0 ? "#b0b3b8" : "#e3e5e8";
    draw.fillRect(Math.round(labelWidth + s * step), 4, 1, height - 8);
  }
  draw.font = "12px system-ui, sans-serif";
  draw.textBaseline = "middle";
  grid.rows.forEach((row, index) => {
    const top = 4 + index * rowHeight;
    draw.fillStyle = "#1b2631";
    draw.fillText(row.label, 6, top + rowHeight / 2);
    const colour = GRID_COLOURS[row.kind];
    const mark = (at, alpha) => {
      draw.globalAlpha = alpha;
      draw.fillStyle = colour;
      draw.beginPath();
      draw.roundRect(x(at) + 1, top + 4, Math.max(3, step * 0.7), rowHeight - 8, 3);
      draw.fill();
    };
    // The bar before, where the playhead has not come yet.
    for (const at of row.before) if (bar < 0 || at > bar) mark(at, 0.25);
    for (const at of row.now) mark(at, 1);
    draw.globalAlpha = 1;
  });
  if (bar >= 0) {
    draw.fillStyle = "#c0392b";
    draw.fillRect(Math.round(x(bar)), 2, 2, height - 4);
  }
}

/** Draws the module's map, the flowchart text `oc-websim` wrote. */
async function drawMap(text) {
  mapText = text;
  $("map-copy").disabled = !text;
  if (!text) {
    $("map-status").textContent = "the module did not answer: nothing to draw";
    return;
  }
  $("map-status").textContent = "drawing…";
  try {
    const mermaid = await loadMermaid();
    mapRenders += 1;
    const { svg } = await mermaid.render(`patch-map-${mapRenders}`, text);
    const map = $("map");
    map.innerHTML = svg;
    map.hidden = false;
    mapLights = readLights(text, map);
    $("map-status").textContent = "";
  } catch (error) {
    $("map-status").textContent = `not drawn: ${error.message}`;
  }
}

function showBanner(text) {
  const banner = $("banner");
  banner.textContent = text;
  banner.hidden = false;
}

function hideBanner() {
  $("banner").hidden = true;
}

// ---------------------------------------------------------------- drawing

const screen = $("screen").getContext("2d");
const screenImage = screen.createImageData(128, 64);
const OLED_ON = [214, 236, 255];
const OLED_OFF = [6, 8, 12];

function drawView({ pixels, status, scope }) {
  const data = screenImage.data;
  for (let i = 0; i < pixels.length; i++) {
    const colour = pixels[i] ? OLED_ON : OLED_OFF;
    data[4 * i] = colour[0];
    data[4 * i + 1] = colour[1];
    data[4 * i + 2] = colour[2];
    data[4 * i + 3] = 255;
  }
  screen.putImageData(screenImage, 0, 0);

  const outputs = status.subarray(0, 4);
  const cvIn = status.subarray(4, 8);
  const triggers = status.subarray(8, 12);
  const buttons = status.subarray(12, 16);
  const ticks = status[16] + status[17] * 2 ** 31;
  for (let i = 0; i < 4; i++) {
    $(`out-level-${i}`).textContent = volts(outputs[i]);
    $(`cv-level-${i}`).textContent = volts(cvIn[i]);
    $(`tr-led-${i}`).classList.toggle("on", triggers[i] !== 0);
    drawScope(i, scope.subarray(i * 256, (i + 1) * 256));
  }
  $("enc-left").classList.toggle("held", buttons[0] !== 0);
  $("enc-right").classList.toggle("held", buttons[1] !== 0);
  $("btn-up").classList.toggle("held", buttons[2] !== 0);
  $("btn-down").classList.toggle("held", buttons[3] !== 0);
  $("status").textContent = `${context.sampleRate} Hz · ${formatTime(ticks)}`;
  showGuide(status[STATUS_MENU] ? "menu" : status[STATUS_APP]);
}

function volts(millivolts) {
  return `${(millivolts / 1000).toFixed(2)} V`;
}

function formatTime(ticks) {
  const seconds = Math.floor(ticks / 1000);
  const minutes = Math.floor(seconds / 60);
  return `${minutes}:${String(seconds % 60).padStart(2, "0")} run`;
}

function drawScope(output, pairs) {
  const canvas = $(`scope-${output}`);
  const g = canvas.getContext("2d");
  const { width, height } = canvas;
  g.fillStyle = "#0b0d12";
  g.fillRect(0, 0, width, height);
  let low = Infinity;
  let high = -Infinity;
  for (const level of pairs) {
    low = Math.min(low, level);
    high = Math.max(high, level);
  }
  // At least ±1 V around the trace, so that silence reads flat.
  const middle = (low + high) / 2;
  const half = Math.max(1000, (high - low) / 2) * 1.15;
  const y = (level) => height / 2 - ((level - middle) / half) * (height / 2);
  if (0 > middle - half && 0 < middle + half) {
    g.strokeStyle = "#2a2f3a";
    g.beginPath();
    g.moveTo(0, y(0) + 0.5);
    g.lineTo(width, y(0) + 0.5);
    g.stroke();
  }
  // One line through each column's two extremes, in the order they came:
  // thin on a slope, and a step stays a step at any span. A column holding
  // an edge goes from one level to the other, never to its middle.
  const step = width / 128;
  g.strokeStyle = TRACE[output];
  g.lineWidth = 1;
  g.lineJoin = "round";
  g.beginPath();
  for (let column = 0; column < 128; column++) {
    const x = column * step + step / 2;
    g.lineTo(x - step / 4, y(pairs[2 * column]));
    g.lineTo(x + step / 4, y(pairs[2 * column + 1]));
  }
  g.stroke();
  $(`out-range-${output}`).textContent = `${volts(low)} … ${volts(high)}`;
}

// ---------------------------------------------------------------- building the panels

function element(tag, attributes = {}, children = []) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attributes)) {
    if (key === "text") node.textContent = value;
    else if (key === "class") node.className = value;
    else node.setAttribute(key, value);
  }
  for (const child of children) node.append(child);
  return node;
}

function select(options, value, onChange) {
  const box = element("select");
  options.forEach((label, index) => box.append(element("option", { value: index, text: label })));
  box.value = value;
  box.addEventListener("change", () => onChange(Number(box.value)));
  return box;
}

function number(value, attributes, onChange) {
  const box = element("input", { type: "number", ...attributes });
  box.value = value;
  box.addEventListener("change", () => onChange(Number(box.value)));
  return box;
}

function buildOutputs() {
  const list = $("output-list");
  list.replaceChildren();
  for (let i = 0; i < 4; i++) {
    const route = select(ROUTES, config.routes[i], (value) => {
      config.routes[i] = value;
      saveConfig();
      send({ op: "route", output: i, route: value });
    });
    route.title = "Where the output plays";
    const span = element("select", { class: "span", title: "How much time the scope shows" });
    SPANS.forEach((millis) => span.append(element("option", { value: millis, text: spanLabel(millis) })));
    span.value = String(config.scopeSpans[i]);
    span.addEventListener("change", () => {
      config.scopeSpans[i] = Number(span.value);
      saveConfig();
      send({ op: "scope", output: i, millis: config.scopeSpans[i] });
    });
    list.append(element("div", { class: "output" }, [
      element("div", { class: "output-head" }, [
        element("strong", { text: "ABCD"[i] }),
        element("span", { class: "level", id: `out-level-${i}`, text: "0.00 V" }),
        element("span", { class: "range", id: `out-range-${i}` }),
        span,
        route,
      ]),
      element("canvas", { id: `scope-${i}`, width: 384, height: 72, class: "scope" }),
    ]));
  }
}

function spanLabel(millis) {
  return millis < 1000 ? `${millis} ms` : `${millis / 1000} s`;
}

function buildTriggers() {
  const list = $("trigger-list");
  list.replaceChildren();
  for (let i = 0; i < 4; i++) {
    const trigger = config.triggers[i];
    const pulse = element("button", { text: "pulse", class: "small" });
    pulse.addEventListener("click", () => send({ op: "pulse", channel: i }));
    const gateBox = element("input", { type: "checkbox" });
    gateBox.addEventListener("change", () => send({ op: "gate", channel: i, high: gateBox.checked }));
    const hand = element("span", { class: "hand" }, [pulse, element("label", {}, [gateBox, " gate"])]);
    const bpm = number(trigger.bpm, { min: 1, max: 999, step: 1, class: "short" }, (value) => {
      trigger.bpm = value;
      saveConfig();
      sendTrigger(i);
    });
    const width = number(trigger.width, { min: 0, max: 100, step: 1, class: "short" }, (value) => {
      trigger.width = value;
      saveConfig();
      sendTrigger(i);
    });
    const clock = element("span", { class: "clock" }, [bpm, " BPM ", width, " %"]);
    const mode = select(["hand", "clock"], trigger.mode === "clock" ? 1 : 0, (value) => {
      trigger.mode = value === 1 ? "clock" : "hand";
      gateBox.checked = false;
      saveConfig();
      sendTrigger(i);
      show();
    });
    const show = () => {
      hand.hidden = trigger.mode !== "hand";
      clock.hidden = trigger.mode !== "clock";
    };
    show();
    list.append(element("div", { class: "input-row" }, [
      element("span", { class: "led", id: `tr-led-${i}` }),
      element("strong", { text: `TR${i + 1}` }),
      mode, hand, clock,
    ]));
  }
}

/** A level kept within the module's range, once the module gave it. */
function clampCv(millivolts) {
  return cvRange ? Math.min(cvRange.max, Math.max(cvRange.min, millivolts)) : millivolts;
}

/**
 * Takes the CV range the module gives: the sliders reach its rails, and the
 * levels kept outside it are brought back in.
 */
function setCvRange(range) {
  cvRange = range;
  $("cv-range").textContent = `${volts(range.min)} to ${volts(range.max)}`;
  cvControls.forEach(({ slider, typed }, i) => {
    const cv = config.cv[i];
    slider.min = range.min;
    slider.max = range.max;
    slider.disabled = false;
    if (cv.millivolts !== clampCv(cv.millivolts)) {
      cv.millivolts = clampCv(cv.millivolts);
      saveConfig();
      sendCv(i);
    }
    slider.value = cv.millivolts;
    typed.value = (cv.millivolts / 1000).toFixed(2);
  });
}

/** Each CV input's hand controls, `{ slider, typed }`, by channel. */
const cvControls = [];

function buildCvs() {
  const list = $("cv-list");
  for (let i = 0; i < 4; i++) {
    const cv = config.cv[i];
    // Disabled until the module gives its range: a slider's default range
    // would set levels the module does not read.
    const slider = element("input", { type: "range", step: 1, disabled: "" });
    slider.value = cv.millivolts;
    const typed = number((cv.millivolts / 1000).toFixed(2), { step: 0.01, class: "short" }, (value) => {
      cv.millivolts = Math.round(clampCv(value * 1000));
      typed.value = (cv.millivolts / 1000).toFixed(2);
      slider.value = cv.millivolts;
      saveConfig();
      sendCv(i);
    });
    slider.addEventListener("input", () => {
      cv.millivolts = Number(slider.value);
      typed.value = (cv.millivolts / 1000).toFixed(2);
      saveConfig();
      sendCv(i);
    });
    slider.addEventListener("dblclick", () => {
      cv.millivolts = 0;
      slider.value = 0;
      typed.value = "0.00";
      saveConfig();
      sendCv(i);
    });
    cvControls[i] = { slider, typed };
    const hand = element("span", { class: "hand" }, [slider, typed, " V"]);
    const field = (key, attributes) => number(cv[key], { class: "short", ...attributes }, (value) => {
      cv[key] = value;
      saveConfig();
      sendCv(i);
    });
    const shape = select(SHAPES, cv.shape, (value) => {
      cv.shape = value;
      saveConfig();
      sendCv(i);
    });
    const lfo = element("span", { class: "lfo" }, [
      shape, " ", field("hertz", { min: 0, max: 500, step: 0.01 }), " Hz ±",
      field("amplitude", { min: 0, max: 10, step: 0.1 }), " V around ",
      field("offset", { min: -5, max: 10, step: 0.1 }), " V",
    ]);
    const mode = select(["hand", "LFO"], cv.mode === "lfo" ? 1 : 0, (value) => {
      cv.mode = value === 1 ? "lfo" : "hand";
      saveConfig();
      sendCv(i);
      show();
    });
    const show = () => {
      hand.hidden = cv.mode !== "hand";
      lfo.hidden = cv.mode !== "lfo";
    };
    show();
    list.append(element("div", { class: "input-row" }, [
      element("strong", { text: `CV${i + 1}` }),
      element("span", { class: "level", id: `cv-level-${i}`, text: "0.00 V" }),
      mode, hand, lfo,
    ]));
  }
}

// ---------------------------------------------------------------- the panel's controls

/** Detents per pixel of wheel or drag. */
const PIXELS_PER_DETENT = { wheel: 40, drag: 12 };

/**
 * An encoder's cap only turns, by the wheel or a drag; its press is the
 * button under it, so that grabbing the cap to turn it never clicks.
 */
function wireEncoder(encoder) {
  const index = Number(encoder.dataset.index);
  const knob = encoder.querySelector(".cap");
  const mark = knob.querySelector(".mark");
  let angle = 0;
  const turn = (detents) => {
    if (!detents) return;
    send({ op: "turn", index, detents });
    angle += detents * 15;
    mark.style.transform = `rotate(${angle}deg)`;
  };
  let wheel = 0;
  knob.addEventListener("wheel", (event) => {
    event.preventDefault();
    wheel -= event.deltaMode === 1 ? event.deltaY * 40 : event.deltaY;
    const detents = Math.trunc(wheel / PIXELS_PER_DETENT.wheel);
    wheel -= detents * PIXELS_PER_DETENT.wheel;
    turn(detents);
  }, { passive: false });

  let drag = null;
  knob.addEventListener("pointerdown", (event) => {
    knob.setPointerCapture(event.pointerId);
    drag = { y: event.clientY };
  });
  knob.addEventListener("pointermove", (event) => {
    if (!drag) return;
    const travel = drag.y - event.clientY;
    const detents = Math.trunc(travel / PIXELS_PER_DETENT.drag);
    if (detents) {
      drag.y -= detents * PIXELS_PER_DETENT.drag;
      turn(detents);
    }
  });
  const release = () => { drag = null; };
  knob.addEventListener("pointerup", release);
  knob.addEventListener("pointercancel", release);
}

/**
 * What lets go of every held button: run when the window loses the focus,
 * whose key-up or pointer-up the page then never sees, and when the module
 * stops.
 */
const releasers = [];

function releaseAll() {
  for (const release of releasers) release();
}

/** A panel button: down while the pointer holds it, however long. */
function wireButton(button) {
  const index = Number(button.dataset.button);
  let down = false;
  button.addEventListener("pointerdown", (event) => {
    button.setPointerCapture(event.pointerId);
    down = true;
    send({ op: "button", index, down: true });
  });
  const release = () => {
    if (!down) return;
    down = false;
    send({ op: "button", index, down: false });
  };
  button.addEventListener("pointerup", release);
  button.addEventListener("pointercancel", release);
  button.addEventListener("lostpointercapture", release);
  releasers.push(release);
}

/**
 * The `long` half of a panel button: one long press, its length counted by
 * the simulator in ticks rather than by a timer of the page.
 */
function wireLong(button) {
  const index = Number(button.dataset.long);
  button.addEventListener("click", () => send({ op: "long", index }));
}

// ---------------------------------------------------------------- keyboard

/**
 * Keys as the terminal simulator binds them, by the QWERTY letter; with the
 * AZERTY layout, `w` and `z` swap, as in the terminal.
 */
const KEYS = [
  { key: "z", what: "pulse TR1 (Shift: gate)", trigger: 0 },
  { key: "x", what: "pulse TR2 (Shift: gate)", trigger: 1 },
  { key: "c", what: "pulse TR3 (Shift: gate)", trigger: 2 },
  { key: "v", what: "pulse TR4 (Shift: gate)", trigger: 3 },
  { key: "a", what: "hold the left encoder", hold: 0 },
  { key: "w", what: "turn the left encoder back (Shift: ×10)", turn: [0, -1] },
  { key: "e", what: "turn the left encoder on (Shift: ×10)", turn: [0, 1] },
  { key: "r", what: "turn the right encoder back (Shift: ×10)", turn: [1, -1] },
  { key: "t", what: "turn the right encoder on (Shift: ×10)", turn: [1, 1] },
  { key: "y", what: "hold the right encoder", hold: 1 },
  { key: "ArrowUp", label: "↑", what: "hold up", hold: 2 },
  { key: "ArrowDown", label: "↓", what: "hold down", hold: 3 },
  { key: "m", what: "up and down together: the app menu", chord: true },
  { key: "o", what: "restart the module", reset: true },
  { key: " ", label: "space", what: "pause / resume", pause: true },
];

/** The binding's letter for a typed one, or the reverse: `w` and `z` swap on AZERTY. */
function swapForLayout(key) {
  if (config.layout !== "azerty") return key;
  return { w: "z", z: "w" }[key] || key;
}

const gates = [false, false, false, false];

/** The buttons held by a key, by index. */
const keysHeld = new Set();
releasers.push(() => {
  for (const index of keysHeld) send({ op: "button", index, down: false });
  keysHeld.clear();
});

function onKey(event, down) {
  if (event.target.closest("input, select, textarea") || event.metaKey || event.ctrlKey || event.altKey) return;
  const typed = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  const key = KEYS.find((entry) => entry.key === swapForLayout(typed));
  if (!key || !running && !key.pause) return;
  event.preventDefault();
  if (key.hold !== undefined) {
    if (event.repeat || down === keysHeld.has(key.hold)) return;
    if (down) keysHeld.add(key.hold);
    else keysHeld.delete(key.hold);
    send({ op: "button", index: key.hold, down });
    return;
  }
  if (!down) return;
  if (key.turn) {
    send({ op: "turn", index: key.turn[0], detents: key.turn[1] * (event.shiftKey ? 10 : 1) });
  } else if (event.repeat) {
    return;
  } else if (key.trigger !== undefined) {
    if (event.shiftKey) {
      gates[key.trigger] = !gates[key.trigger];
      send({ op: "gate", channel: key.trigger, high: gates[key.trigger] });
    } else {
      send({ op: "pulse", channel: key.trigger });
    }
  } else if (key.chord) {
    send({ op: "chord" });
  } else if (key.reset) {
    send({ op: "reset" });
  } else if (key.pause) {
    togglePause();
  }
}

function buildKeyTable() {
  const table = $("key-table");
  table.replaceChildren(...KEYS.map((key) => element("tr", {}, [
    element("td", {}, [element("kbd", { text: key.label || swapForLayout(key.key) })]),
    element("td", { text: key.what }),
  ])));
}

// ---------------------------------------------------------------- demos

/** The demo `?demo=` names, if the page offers it. */
function requestedDemo() {
  const id = new URLSearchParams(location.search).get("demo");
  return demos.find((entry) => entry.id === id) || null;
}

/** Lists the demos; a page built without them simply offers none. */
async function loadDemos() {
  try {
    const response = await fetch("demos/index.json", { cache: "no-cache" });
    if (!response.ok) return;
    demos = (await response.json()).demos || [];
  } catch (_) {
    return;
  }
  if (!demos.length) return;
  const list = $("demo-list");
  list.replaceChildren(...demos.map((entry) => element("option", { value: entry.id, text: entry.title })));
  const wanted = requestedDemo();
  if (wanted) {
    list.value = wanted.id;
    $("power").textContent = `Power on: ${wanted.title}`;
  }
  const about = () => {
    const entry = demos.find((candidate) => candidate.id === list.value);
    $("demo-about").textContent = entry ? entry.about : "";
  };
  list.addEventListener("change", about);
  about();
  $("demos").hidden = false;
}

/**
 * Starts the demo chosen: its inputs and routes set, the module restarted on
 * its patches, powered on first if need be.
 */
async function playDemo() {
  const entry = demos.find((candidate) => candidate.id === $("demo-list").value);
  if (!entry) return;
  // Made within the click, before any wait: browsers start audio only
  // during a gesture.
  if (!context) context = newContext();
  $("demo").disabled = true;
  try {
    const response = await fetch(`demos/${entry.id}.patches`, { cache: "no-cache" });
    if (!response.ok) throw new Error(`its patches did not load (${response.status})`);
    demo = { entry, patches: await response.arrayBuffer() };
  } catch (error) {
    showBanner(`The demo could not start: ${error.message}`);
    $("demo").disabled = false;
    return;
  }
  (entry.triggers || []).forEach((trigger, channel) => {
    if (trigger) Object.assign(config.triggers[channel], trigger);
  });
  if (entry.routes) config.routes = [...entry.routes];
  saveConfig();
  buildTriggers();
  buildOutputs();
  $("note").textContent = `demo ${entry.title}: its patches stay in this session; `
    + "Download patches keeps them";
  $("demo").disabled = false;
  if (node) boot();
  else await powerOn();
}

/** Back to the patches this browser keeps, at the next boot. */
function leaveDemo() {
  demo = null;
}

// ---------------------------------------------------------------- guides

/** Reads which guide shows each applet; a page built without them keeps its list. */
async function loadGuides() {
  try {
    const response = await fetch("guides/index.json", { cache: "no-cache" });
    if (!response.ok) return;
    const map = await response.json();
    guides = new Map((map.guides || []).map((entry) => [entry.app, entry]));
    guideList = map.list || null;
  } catch (_) {
    // The panel keeps the list of guides it opened on.
  }
}

/**
 * Shows in the panel the guide of applet `app` once the focus moves to it,
 * or the list of guides, the applets on offer, once `app` is "menu": the
 * app menu opened. A reader browsing the guides keeps the page they chose
 * until either changes.
 */
function showGuide(app) {
  if (app === guideShown) return;
  const entry = app === "menu" ? (guideList && { name: null, path: guideList }) : guides.get(app);
  if (!entry) return;
  guideShown = app;
  const url = new URL(`guides/${entry.path}`, location.href).href;
  $("guide-title").textContent = entry.name ? `Guide: ${entry.name}` : "Applet guides";
  // A guide the module chose starts the panel's history afresh.
  guideHistory = [];
  replaceGuide(url);
}

/**
 * Shows `url` in the panel, replaced rather than navigated: the panel adds
 * no step to the page's history, which the browser's back button would
 * walk through.
 */
function replaceGuide(url) {
  const frame = $("guide-frame");
  try {
    frame.contentWindow.location.replace(url);
  } catch (_) {
    frame.src = url;
  }
}

/** The list of the guides, as an address: its versioned path once known. */
function guideListUrl() {
  return new URL(guideList ? `guides/${guideList}` : "guides/", location.href).href;
}

/**
 * Back to the page the panel showed before its last link; with none left,
 * to the list of the guides, where Back stops.
 */
function guideBack() {
  const url = guideHistory.pop() || guideListUrl();
  if (url) replaceGuide(url);
}

/** Whether `url` is the list of the guides, whatever its version. */
function isGuideList(url) {
  const list = new URL("guides/", location.href);
  const here = new URL(url);
  return here.origin === list.origin && here.pathname === list.pathname;
}

/**
 * Takes over the links of the page the panel just loaded: one to another
 * page of the guides opens in the panel, replaced, the page it leaves kept
 * for Back; one to another site keeps its own tab. The Back button and the
 * "open in a new tab" link follow the page shown.
 */
function adoptGuidePage() {
  const inner = $("guide-frame").contentWindow;
  let here;
  try {
    here = inner.location.href;
  } catch (_) {
    return;
  }
  $("guide-open").href = here;
  $("guide-back").disabled = guideHistory.length === 0 && isGuideList(here);
  const guidesPath = new URL("guides/", location.href).pathname;
  inner.document.addEventListener("click", (event) => {
    const link = event.target.closest && event.target.closest("a[href]");
    if (!link || link.target === "_blank" || event.defaultPrevented) return;
    if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    // Resolved by the browser already: never throws.
    const url = new URL(link.href);
    if (url.origin !== location.origin || !url.pathname.startsWith(guidesPath)) return;
    event.preventDefault();
    if (url.href === here) return;
    if (guideHistory[guideHistory.length - 1] !== here) guideHistory.push(here);
    replaceGuide(url.href);
  });
}

/**
 * Wires the page the panel just loaded: its keys passed on to the panel
 * (the frame, of this origin, has the keyboard after a click in it), its
 * links taken over.
 */
function onGuideLoad() {
  const inner = $("guide-frame").contentWindow;
  try {
    // Once per page: the start and the frame's load may both see it.
    if (guideWired.has(inner.document)) return;
    guideWired.add(inner.document);
    inner.addEventListener("keydown", (event) => onKey(event, true));
    inner.addEventListener("keyup", (event) => onKey(event, false));
    inner.addEventListener("blur", releaseAll);
  } catch (_) {
    return;
  }
  adoptGuidePage();
}

// ---------------------------------------------------------------- page controls

async function togglePause() {
  if (!context) return;
  if (context.state === "running") {
    await context.suspend();
    $("pause").textContent = "Resume";
    $("status").textContent = "paused";
  } else {
    await context.resume();
    $("pause").textContent = "Pause";
  }
}

function readFile(input, kind) {
  const file = input.files[0];
  input.value = "";
  if (!file) return;
  file.arrayBuffer().then((bytes) => {
    if (kind === "patches" && isPatchFile(bytes)) send({ op: "loadPatchFile", bytes });
    else send({ op: "load", kind, bytes });
  });
}

/**
 * Whether `bytes` are a patch file, the text `cargo probe save` writes,
 * rather than a patches image: text in UTF-8 with no zero byte, where a
 * flash image is mostly erased bytes and zeros.
 */
function isPatchFile(bytes) {
  const view = new Uint8Array(bytes);
  if (!view.length || view.includes(0)) return false;
  try {
    new TextDecoder("utf-8", { fatal: true }).decode(view);
    return true;
  } catch {
    return false;
  }
}

/** What the page says of a patch file the module loaded, by its result. */
const PATCH_FILE_VERDICT = {
  0: "patch file loaded",
  1: "patch file loaded, but for what the module does not have:",
  [-1]: "that file is neither a patches image nor a patch file:",
  [-2]: "the module is not running",
  [-3]: "the patch file loaded only in part:",
};

function main() {
  loadGuides();
  // The secure context first: outside one, browsers hide AudioWorkletNode,
  // and the next check would blame the browser rather than the address.
  if (!window.isSecureContext) {
    showBanner("Open this page over https or from localhost: audio worklets need a secure context.");
    $("power").disabled = true;
    return;
  }
  if (!window.AudioWorkletNode || !window.WebAssembly) {
    showBanner("This browser cannot run the simulator: it needs Web Audio worklets and WebAssembly.");
    $("power").disabled = true;
    return;
  }
  buildOutputs();
  buildTriggers();
  buildCvs();
  buildKeyTable();
  document.querySelectorAll(".encoder").forEach(wireEncoder);
  document.querySelectorAll("[data-button]").forEach(wireButton);
  document.querySelectorAll("[data-long]").forEach(wireLong);
  $("chord").addEventListener("click", () => send({ op: "chord" }));

  const gain = $("gain");
  gain.value = config.gain;
  gain.addEventListener("input", () => {
    config.gain = Number(gain.value);
    saveConfig();
    send({ op: "gain", permille: config.gain });
  });

  for (const radio of document.querySelectorAll('input[name="layout"]')) {
    radio.checked = radio.value === config.layout;
    radio.addEventListener("change", () => {
      config.layout = radio.value;
      saveConfig();
      buildKeyTable();
    });
  }

  $("power").addEventListener("click", () => (requestedDemo() ? playDemo() : powerOn()));
  $("demo").addEventListener("click", playDemo);
  loadDemos();
  $("pause").addEventListener("click", togglePause);
  $("restart").addEventListener("click", () => {
    if (running) send({ op: "reset" });
    else boot();
  });
  $("map-draw").addEventListener("click", () => {
    mapWanted.draw = true;
    send({ op: "map" });
  });
  $("grid-follow").addEventListener("click", () => {
    if (grid.rows.length) {
      stopRhythms();
      return;
    }
    mapWanted.grid = true;
    send({ op: "map" });
  });
  $("map-live").addEventListener("change", (event) => {
    if (!event.target.checked) unlightMap();
  });
  $("map-copy").addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(mapText);
      $("map-status").textContent = "copied";
    } catch {
      $("map-status").textContent = "the browser refused the clipboard";
    }
  });
  $("export-settings").addEventListener("click", () => {
    pendingDownload = "settings";
    send({ op: "images" });
  });
  $("export-patches").addEventListener("click", () => {
    pendingDownload = "patches";
    send({ op: "images" });
  });
  $("import-settings").addEventListener("change", (event) => readFile(event.target, "settings"));
  $("import-patches").addEventListener("change", (event) => readFile(event.target, "patches"));
  $("forget").addEventListener("click", () => {
    leaveDemo();
    storeImage("settings", null);
    storeImage("patches", null);
    $("note").textContent = "settings and patches forgotten; the module starts afresh";
    boot();
  });
  $("record").addEventListener("click", () => {
    setRecording(!recording);
    send({ op: "record", on: recording });
  });

  window.addEventListener("keydown", (event) => onKey(event, true));
  window.addEventListener("keyup", (event) => onKey(event, false));
  window.addEventListener("blur", releaseAll);
  // A click in the guide gives its frame the keyboard: the frame, of this
  // origin, passes its keys on, or the panel would stop answering them.
  const frame = $("guide-frame");
  frame.addEventListener("load", onGuideLoad);
  // The script is a module, run after the page is parsed: the frame may
  // have loaded its first page already, with no listener to see it.
  try {
    const doc = frame.contentDocument;
    if (doc && doc.readyState === "complete" && frame.contentWindow.location.href !== "about:blank") {
      onGuideLoad();
    }
  } catch (_) {
    // A page of another origin: nothing to wire.
  }
  $("guide-back").addEventListener("click", guideBack);
}

main();
