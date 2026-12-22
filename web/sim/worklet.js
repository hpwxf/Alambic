// The simulator's audio worklet (journal/D-064): it owns the WebAssembly
// module, renders each block of samples, and sends the page what to show
// about sixty times a second.
//
// The module imports nothing and exports functions over integers (see
// `crates/oc-websim/src/abi.rs`). A function that returns an address gives
// where its result lies in the module's memory; it is read at once, since a
// later call may grow the memory and detach every view on it. This scope has
// no TextDecoder: text goes to the page as bytes.

/** Length of `oc_sim_status`'s block, in i32. */
const STATUS_LEN = 20;
/** Length of `oc_sim_signals`' block, in i32 (`crates/oc-websim/src/signals.rs`). */
const SIGNALS_LEN = 430;
/** Values in `oc_sim_scope`'s block: four outputs, 128 pairs of extremes. */
const SCOPE_LEN = 4 * 2 * 128;
/** Pixels of the screen. */
const PIXELS = 128 * 64;
/** Views sent a second. */
const VIEWS_PER_SECOND = 60;

class AlambicProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    /** The compiled module, instantiated again at each boot. */
    this.module = WebAssembly.compile(options.processorOptions.wasm);
    this.exports = null;
    /** Between a boot and its instance: gestures wait in `queue`. */
    this.booting = false;
    this.queue = [];
    this.sinceView = 0;
    this.port.onmessage = (event) => this.receive(event.data);
  }

  receive(message) {
    if (message.op === "boot") {
      this.boot(message);
    } else if (this.exports) {
      this.guard(() => this.apply(message));
    } else if (this.booting) {
      this.queue.push(message);
    }
    // Otherwise the module stopped: the gesture is dropped, never replayed
    // into the instance the user's Restart boots.
  }

  /** Starts a fresh module, with the flash images the page keeps. */
  async boot({ settings, patches }) {
    this.exports = null;
    this.booting = true;
    try {
      const instance = await WebAssembly.instantiate(await this.module, {});
      const x = instance.exports;
      const rate = x.oc_sim_start(Math.round(sampleRate));
      const cvRange = { min: x.oc_sim_cv_min(), max: x.oc_sim_cv_max() };
      this.exports = x;
      const kept = {
        settings: this.keep("settings", settings),
        patches: this.keep("patches", patches),
      };
      const queued = this.queue;
      this.queue = [];
      this.booting = false;
      for (const message of queued) this.apply(message);
      this.port.postMessage({ type: "ready", rate, kept, cvRange });
    } catch (error) {
      this.fail(error);
    }
  }

  /** Hands a flash image (or none) to the module; returns its verdict. */
  keep(kind, bytes) {
    const x = this.exports;
    const len = bytes ? bytes.byteLength : 0;
    if (len) {
      // Null for a file larger than any image: nothing is written, and the
      // module refuses the size below.
      const at = x.oc_sim_inbox(len);
      if (at) new Uint8Array(x.memory.buffer, at, len).set(new Uint8Array(bytes));
    }
    return kind === "settings" ? x.oc_sim_keep_settings(len) : x.oc_sim_keep_patches(len);
  }

  /** The `len` bytes of the module's outbox, copied out. */
  outbox(len) {
    const x = this.exports;
    const at = x.oc_sim_outbox();
    return new Uint8Array(x.memory.buffer, at, len).slice();
  }

  apply(message) {
    const x = this.exports;
    switch (message.op) {
      case "button": x.oc_sim_button(message.index, message.down ? 1 : 0); break;
      case "long": x.oc_sim_long_press(message.index); break;
      case "turn": x.oc_sim_turn(message.index, message.detents); break;
      case "chord": x.oc_sim_chord(); break;
      case "pulse": x.oc_sim_pulse(message.channel); break;
      case "gate": x.oc_sim_gate(message.channel, message.high ? 1 : 0); break;
      case "cvHand": x.oc_sim_cv_hand(message.channel, message.millivolts); break;
      case "cvLfo":
        x.oc_sim_cv_lfo(message.channel, message.shape, message.millihertz,
          message.amplitude, message.offset);
        break;
      case "triggerHand": x.oc_sim_trigger_hand(message.channel); break;
      case "triggerClock":
        x.oc_sim_trigger_clock(message.channel, message.decibpm, message.width);
        break;
      case "route": x.oc_sim_route(message.output, message.route); break;
      case "gain": x.oc_sim_gain(message.permille); break;
      case "reset": x.oc_sim_reset(); break;
      case "scope": x.oc_sim_scope_span(message.output, message.millis); break;
      case "record": {
        const len = x.oc_sim_record(message.on ? 1 : 0);
        if (!message.on) this.port.postMessage({ type: "scenario", bytes: this.outbox(len) });
        break;
      }
      case "map":
        this.port.postMessage({ type: "map", bytes: this.outbox(x.oc_sim_patch_map()) });
        break;
      case "images": {
        const settings = this.outbox(x.oc_sim_settings_image());
        const patches = this.outbox(x.oc_sim_patches_image());
        this.port.postMessage({ type: "images", which: message.which, settings, patches });
        break;
      }
      case "loadPatchFile": {
        const len = message.bytes.byteLength;
        const at = x.oc_sim_inbox(len);
        if (at) new Uint8Array(x.memory.buffer, at, len).set(new Uint8Array(message.bytes));
        const result = at ? x.oc_sim_load_patch_file(len) : -1;
        const note = at
          ? this.outbox(x.oc_sim_outbox_len())
          : new TextEncoder().encode("the file is too large");
        this.port.postMessage({ type: "patchFileLoaded", result, note });
        break;
      }
      case "load":
        this.port.postMessage({
          type: "loaded", kind: message.kind, bytes: message.bytes,
          result: this.keep(message.kind, message.bytes),
        });
        break;
      default:
        break;
    }
  }

  /** Runs `body`; a trap stops the module and tells the page why. */
  guard(body) {
    try {
      body();
      return true;
    } catch (error) {
      this.fail(error);
      return false;
    }
  }

  fail(error) {
    let panic = new Uint8Array(0);
    if (this.exports) {
      try {
        panic = this.outbox(this.exports.oc_sim_panic());
      } catch (_) {
        // The memory is still readable after a trap; if not, the error says enough.
      }
    }
    this.exports = null;
    this.booting = false;
    this.queue = [];
    this.port.postMessage({ type: "crash", error: String(error), panic });
  }

  process(_inputs, outputs) {
    const out = outputs[0];
    const left = out[0];
    const right = out[1] || out[0];
    const frames = left.length;
    if (!this.exports) {
      left.fill(0);
      right.fill(0);
      return true;
    }
    this.guard(() => {
      const x = this.exports;
      // A render gives at most the module's own limit: a longer block is
      // rendered in parts, each read only as far as it goes.
      let done = 0;
      while (done < frames) {
        const at = x.oc_sim_render(frames - done);
        const count = x.oc_sim_rendered();
        if (!count) break;
        const samples = new Float32Array(x.memory.buffer, at, 2 * count);
        for (let i = 0; i < count; i++) {
          left[done + i] = samples[2 * i];
          right[done + i] = samples[2 * i + 1];
        }
        done += count;
      }
      left.fill(0, done);
      right.fill(0, done);
      this.sinceView += frames;
      if (this.sinceView >= sampleRate / VIEWS_PER_SECOND) {
        this.sinceView = 0;
        this.sendView();
      }
    });
    return true;
  }

  /** The screen, the levels, the scopes and any image or note to keep. */
  sendView() {
    const x = this.exports;
    // Each export called before `memory.buffer` is read: a call that grew
    // the memory would detach a view taken before it.
    const pixelsAt = x.oc_sim_pixels();
    const pixels = new Uint8Array(x.memory.buffer, pixelsAt, PIXELS).slice();
    const statusAt = x.oc_sim_status();
    const status = new Int32Array(x.memory.buffer, statusAt, STATUS_LEN).slice();
    const scopeAt = x.oc_sim_scope();
    const scope = new Int16Array(x.memory.buffer, scopeAt, SCOPE_LEN).slice();
    const signalsAt = x.oc_sim_signals();
    const signals = new Int32Array(x.memory.buffer, signalsAt, SIGNALS_LEN).slice();
    const view = { type: "view", pixels, status, scope, signals };
    const unsaved = x.oc_sim_take_unsaved();
    if (unsaved & 1) view.settings = this.outbox(x.oc_sim_settings_image());
    if (unsaved & 2) view.patches = this.outbox(x.oc_sim_patches_image());
    const note = x.oc_sim_take_note();
    if (note) view.note = this.outbox(note);
    const transfer = [pixels.buffer, status.buffer, scope.buffer, signals.buffer];
    for (const key of ["settings", "patches", "note"]) {
      if (view[key]) transfer.push(view[key].buffer);
    }
    this.port.postMessage(view, transfer);
  }
}

registerProcessor("alambic", AlambicProcessor);
