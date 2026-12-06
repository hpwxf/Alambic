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
const STATUS_LEN = 18;
/** Values in `oc_sim_scope`'s block: four outputs, 128 low / high pairs. */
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
    this.queue = [];
    this.scopeWindow = 480;
    this.sinceView = 0;
    this.port.onmessage = (event) => this.receive(event.data);
  }

  receive(message) {
    if (message.op === "boot") {
      this.boot(message);
    } else if (this.exports) {
      this.guard(() => this.apply(message));
    } else {
      this.queue.push(message);
    }
  }

  /** Starts a fresh module, with the flash images the page keeps. */
  async boot({ settings, patches }) {
    this.exports = null;
    try {
      const instance = await WebAssembly.instantiate(await this.module, {});
      const x = instance.exports;
      const rate = x.oc_sim_start(Math.round(sampleRate));
      this.exports = x;
      const kept = {
        settings: this.keep("settings", settings),
        patches: this.keep("patches", patches),
      };
      const queued = this.queue;
      this.queue = [];
      for (const message of queued) this.apply(message);
      this.port.postMessage({ type: "ready", rate, kept });
    } catch (error) {
      this.fail(error);
    }
  }

  /** Hands a flash image (or none) to the module; returns its verdict. */
  keep(kind, bytes) {
    const x = this.exports;
    const len = bytes ? bytes.byteLength : 0;
    if (len) {
      const at = x.oc_sim_inbox(len);
      new Uint8Array(x.memory.buffer, at, len).set(new Uint8Array(bytes));
    }
    return kind === "settings" ? x.oc_sim_keep_settings(len) : x.oc_sim_keep_patches(len);
  }

  /** The `len` bytes of the module's outbox, copied out. */
  outbox(len) {
    const x = this.exports;
    return new Uint8Array(x.memory.buffer, x.oc_sim_outbox(), len).slice();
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
      case "scope": this.scopeWindow = message.window; break;
      case "record": {
        const len = x.oc_sim_record(message.on ? 1 : 0);
        if (!message.on) this.port.postMessage({ type: "scenario", bytes: this.outbox(len) });
        break;
      }
      case "images": {
        const settings = this.outbox(x.oc_sim_settings_image());
        const patches = this.outbox(x.oc_sim_patches_image());
        this.port.postMessage({ type: "images", which: message.which, settings, patches });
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
      const at = x.oc_sim_render(frames);
      const samples = new Float32Array(x.memory.buffer, at, 2 * frames);
      for (let i = 0; i < frames; i++) {
        left[i] = samples[2 * i];
        right[i] = samples[2 * i + 1];
      }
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
    const pixels = new Uint8Array(x.memory.buffer, x.oc_sim_pixels(), PIXELS).slice();
    const status = new Int32Array(x.memory.buffer, x.oc_sim_status(), STATUS_LEN).slice();
    const scope = new Int16Array(x.memory.buffer, x.oc_sim_scope(this.scopeWindow), SCOPE_LEN).slice();
    const view = { type: "view", pixels, status, scope };
    const unsaved = x.oc_sim_take_unsaved();
    if (unsaved & 1) view.settings = this.outbox(x.oc_sim_settings_image());
    if (unsaved & 2) view.patches = this.outbox(x.oc_sim_patches_image());
    const note = x.oc_sim_take_note();
    if (note) view.note = this.outbox(note);
    const transfer = [pixels.buffer, status.buffer, scope.buffer];
    for (const key of ["settings", "patches", "note"]) {
      if (view[key]) transfer.push(view[key].buffer);
    }
    this.port.postMessage(view, transfer);
  }
}

registerProcessor("alambic", AlambicProcessor);
