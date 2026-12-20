# D-072 — `MORTAR`: a percussion voice, the kick first, nine models

| | |
|---|---|
| **Identifier** | D-072 |
| **Date** | 2026-12-20 (last revision, [R-new-env-port](#r-new-env-port)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | branch `mortar`: this entry and the step's plan, then the DSP, then the applet; [R-new-env-port](#r-new-env-port): branch `shared-sources`, step 28 |
| **Relations** | the fifth generator of D-044, composed in `apps/sound.rs`; DSP in `oc-dsp` in `f32` with integer phases (D-038, D-039), prepared by `Generator::setup` (D-040); a strike passed through the parameters by a `strike` counter, as `ACIDITY`'s (D-051) and `ENTROPIC`'s (D-061); an applet in D-043's registry, D-021's `SOUND` column, born through `fresh` (D-057); its port routed by D-046; CV inputs through `oc_core::modulation` and the host's pool (D-036, D-045, D-056); `NOTE` and `LEVEL` from `apps/common` (D-052); one directory and guide (D-063) |

## 1. Context

The request (2026-12-16): a new percussion applet, starting with a kick. Other instruments (snare, hats…) are to
follow in the same applet. Its name evokes alchemy and noise: **`MORTAR`**, the alchemist's mortar, struck again and
again, and the mortar that booms.

Choices given by the user the same day:

* one voice per instance, an instrument picked by a setting; four slots give four drums;
* several models of kick rather than one;
* the `SOUND` column of the app menu;
* one output to start with; a second voice, on a second port, likely once one voice proves itself.

## 2. Options considered

**How the instruments are organised:**

* one voice per instance, an `INSTR` selector, as `ENTROPIC`'s `ALGO`;
* a kit in one instance, a port and a trigger input per drum: the setup and the state as large as every drum
  together;
* one applet per drum, each with its `AppId` and guide.

**The kick's synthesis:**

* one model in the manner of the TR-808 (a sine falling in pitch, a long decay, a tone control);
* one in the manner of the TR-909 (a shaped oscillator, a sharp sweep, a noise click);
* **several models** behind a `MODEL` setting, the same settings read by each in its own way.

**The 808's body:** a resonant filter struck by a pulse, as the circuit's bridged-T network; a sine whose level
falls, the same sound once the resonator is reset at each strike.

**A strike while the last one still rings:** starting again from silence (a step in the output); adding the new
strike to the ringing (the 808's resonator, unbounded); starting again from silence with the old output fading out
in a millisecond.

**Settings per model:** each model keeping its own values, as `ENTROPIC`'s algorithms; one set shared by the models.

**Ports:** `OUT` alone; `OUT` and an envelope port `ENV` (a jack taken by every instance, so that a third kick
finds none free).

**The illustration:** the settings alone; an envelope computed from the settings; the hit itself, rendered by a copy
of the voice at a lower rate, drawn as it will sound.

**More kicks (R1):** an acoustic drum's membrane (its first modes); a folded and saturated sine (hard techno); a
trap bass's glide; a layered punch and sub; an electronic drum's falling filter; the 808's resonator itself; a
plucked string (Karplus-Strong: a delay line of some 6 KiB per voice, in every instance's state); phase distortion
(too near `FM`).

**A setting that moves while the hit is drawn:** starting the drawing again at once (under a moving input it never
completes); finishing it first, then drawing where the settings went; keying it on the panel's values alone (an
input's effect not drawn).

**An accent read a tick after its strike:** the level stepping to the accented one; the level gliding to it.

## 3. Decision

Usage details (settings, ranges, pages, screen) are in the applet's guide, `crates/oc-core/src/apps/mortar/README.md`.
This field keeps the choices.

**A generator**, `MortarGenerator`, the fifth variant of `Sound`. Integer parameters (`Eq`, `Hash`); the voice
renders lane 0, the other lanes rest at 0 V.

**One voice per instance**, port `OUT` (audio, A at start); inputs `TRIG` (`TR1`, its rising edge strikes) and
`ACC` (`TR2`, high at the strike or within 2 ms accents it, as `ACIDITY`'s). No CV input assigned at start
(D-061, R6's reason). The voice is a value of its own (`oc_dsp::mortar::MortarVoice`), so that a second one, on a
second port, can be added beside it.

**`INSTR`** picks the instrument: `KICK` alone for now; each instrument to come brings its models.

**`MODEL`**, for the kick, among nine, each reading the same settings:

* `808`: a sine, a gentle sweep by default; `TONE` a low-pass on the whole output, `CLICK` the trigger's pulse
  leaking through it;
* `909`: the sine through a saturation whose amount is `TONE`; `CLICK` a short burst of noise;
* `FM`: the sine's phase modulated by a second sine at twice its pitch (a harmonic ratio: at 1.5 the sound would
  repeat at half `NOTE`), held under half the rate on its own; the index set by `TONE` and falling with the sweep;
  `CLICK` the same burst of noise;
* `ACOUSTIC`: a circular membrane's first three modes (1, 1.59, 2.14), the upper two ringing for half and three
  tenths of `DECAY`, their weight set by `TONE`, added to the fundamental at its full level, their sum rounded
  above the knee (below); `CLICK` the burst of noise, the whole under a 4 kHz low-pass (the beater);
* `HARD`: the sine folded (a sine of the level, up to five quarter turns at a full `TONE`), then saturated off its
  centre (an even harmonic; silence kept at zero); `CLICK` a pulse with noise;
* `BASS`: `909`'s saturation, gentler (a gain of four at most); struck while the last hit still sounds (above −40
  dB), the pitch starts `SWEEP` above the note last struck (not above its sweep under way: a roll does not climb)
  and glides to `NOTE` in `BEND`; after silence, as the others; `CLICK` the burst of noise;
* `LAYER`: a sub on `NOTE` at its full level and a punch one to four octaves above it (`TONE`), weighed 0.8
  against it, ringing for 120 ms at most, both swept, their sum rounded above the knee; `CLICK` the burst of noise;
* `SIMMONS`: the sine mixed with noise (up to 70 % of the body at a full `CLICK`, which has no transient of its own
  here) through two poles whose cutoff falls with the sweep to two octaves above `NOTE`, opened up to seven octaves
  above that by `TONE`;
* `RESONANT`: the 808's bridged T: a resonator (a magic circle, its area kept whatever the sine's error) on the
  swept pitch, falling by 60 dB over `DECAY`, struck by a pulse whose time constant `TONE` takes from 0.5 ms down to
  0.05 ms; a strike adds to what still rings, rounded above the knee; `CLICK` the pulse leaking through.

**The knee**, for a body that may pass one (`ACOUSTIC`, `LAYER`, `RESONANT`): linear to 0.7 of the peak, the excess
above it rounded by `tanh` within one. Dividing the body by its partials' worst sum instead would lower the tail
that rings once they have faded (to a third of `LEVEL` under `ACOUSTIC` at a full `TONE`).

**Common to the models:** the pitch starts `SWEEP` semitones above `NOTE` and falls back to it exponentially, `BEND`
its time constant; the level falls by 60 dB in `DECAY`; `DRIVE` saturates the output (`tanh(g x) / tanh(g)`, as
`ACIDITY`'s); an unaccented hit is lowered by half of `ACCENT`, an accented one keeps the full level and a stronger
click; the output held within `LEVEL`. One set of values, shared by the models.

**A strike** resets the phase (every hit starts on a zero crossing, its first cycle the same) and starts the
envelopes again; what the output held then fades out in about a millisecond beside the new hit. A change of the
hit's level under way (an accent read a tick late, `LEVEL` under an input) glides there in about a millisecond.
A strike count of zero is a fresh applet's and starts nothing, the count skipping it when it wraps: a patch loaded
over a voice that has played, its count elsewhere, does not strike it.

**The DSP** in `oc_dsp::mortar`, in `f32` with integer phases (D-039): the falls, the pitch, the filter and the
shaping prepared in `Setup::new`; per sample, at most, an `exp2` for the sweep and two more for `SIMMONS`'s cutoff,
three sines (`ACOUSTIC`), a `tanh` (a division) for the drive and one more under `909`, `HARD` and `RESONANT`, as
`ACIDITY`'s; no other division, and no 64-bit conversion (a library call). A strike under `RESONANT` over itself
lets the gain glide, the ringing under it, a tail still fading fading on; one that turns another model's hit to `RESONANT` fades it out as the
others do.

**The illustration:** the applet renders a copy of the voice at 12 kHz, 256 samples a tick at most, into a column's
lowest and highest level, over the first half of `DECAY`; drawn under the settings, scaled to its own peak. A
drawing under way is finished before the settings that moved meanwhile are taken, then drawn again where they went.
The samples are rendered by `MortarVoice::extremes`, in `oc-dsp`, at its speed (D-038). A playhead follows the hit
under way, solid for an accented one.

**Integration:** `SOUND` category, after `ENTROPIC`; `AppId::Mortar` (15).

## 4. Why

* **One voice and a selector rather than a kit or an applet per drum.** One generator per instance is the
  repository's mechanism (D-044, D-046): four slots give four drums without a setup as large as a kit. One applet
  for all drums keeps one guide, one menu entry and one set of shared settings (`NOTE`, `LEVEL`, `DECAY`).
* **Several models rather than one.** The two classic kicks and a third, metallic one cost one selector, the
  settings being shared. The six of R1 fill what they left: an acoustic kick, a hard one, a bass to play, a modern
  layered one, an electronic drum, and the 808's ringing sum; each costs a few multiplications more per sample,
  never a buffer. A plucked string would need a delay line in every instance's state.
* **A sine rather than a resonator for `808`, the resonator as `RESONANT`.** Reset at each strike, the resonator rings the same exponentially
  falling sine; the sine costs neither a `tan` per sample under the sweep nor a pulse's normalisation. What the
  resonator alone does, a strike adding to what rings, is `RESONANT`'s: the magic circle turns it without a `tan`.
* **A fade of the old output rather than a step or a sum.** A step clicks at every retrigger; a sum may double the
  level past the outputs' range (−3 V at the bottom); a millisecond's fade keeps neither. `RESONANT` sums, as its
  circuit does, rounded above a knee so that the sum stays within `LEVEL`.
* **One set of settings rather than one per model.** Comparing models on the same patch is what the selector is for;
  per-model values would triple the state for little.
* **`OUT` alone rather than an `ENV` port.** Every port took a free jack at start: with two, a third instance would
  get none. The user asked for one output first. A port may start routed nowhere since
  ([R-new-env-port](#r-new-env-port)); `ENV` has not been asked for.
* **A drawing finished before the next rather than started again or keyed on the panel.** Started again at every
  move, a drawing under an LFO or a CV's noise never completes and costs its samples every tick; keyed on the panel,
  it leaves out what an input does to the sound.
* **A level that glides rather than steps.** An accent read a tick after its strike would step the level a
  millisecond into the hit.
* **The hit drawn by a copy of the voice rather than an envelope computed.** The picture is the sound (its sweep,
  its click, its saturation), the same on the three backends and in the reference screens, as `ENTROPIC`'s measured
  spectrum (D-061).

## 5. What would change our mind

* A hit late or uneven by a tick: a strike reaches the voice at the next tick (up to 1 ms, D-040); a strike passed
  straight to the audio interrupt.
* `voice` above 2 µs per `MORTAR` on the module, or `update` too costly under four instances drawing at once (an
  input moving on each): fewer samples a tick for the picture, or drawn for the instance with the focus only.
* A second voice proved useful: a second port, its own inputs and settings, a revision of this entry.
* A snare or hats asked for: new instruments under `INSTR`, each with its models, a revision of this entry.
* A model unused once tried on the module, or two that sound alike: removed, a revision of this entry.

## Revisions

<a id="r0"></a>
### R0 — 2026-12-16

Initial decision: a percussion applet `MORTAR`, one voice per instance, `INSTR` with `KICK` alone, three models
(`808`, `909`, `FM`) sharing one set of settings, port `OUT`, inputs `TRIG` and `ACC`, the hit drawn by a copy of the
voice.

<a id="r1"></a>
### R1 — 2026-12-16

At the user's request, six kick models beside the first three: `ACOUSTIC`, `HARD`, `BASS`, `LAYER`, `SIMMONS`,
`RESONANT` (field 3). The resonator set aside for `808` comes back as a model of its own, a strike adding to what
rings. Fields 2 to 5 updated.

<a id="r2"></a>
### R2 — 2026-12-18

From the review after the line's rebase: a strike count of zero starts nothing and the count skips it, so that a
patch loaded over a voice that has played no longer strikes it; `LEVEL` under an input glides as field 3 said, where
it stepped once a tick; a strike under `RESONANT` over itself keeps the tail still fading (field 3).

<a id="r-new-env-port"></a>
### R-new-env-port — 2026-12-20

A port may start routed nowhere (D-046,
[R-new-unrouted-start](D-046-simultaneous-applets-and-routing.md#r-new-unrouted-start)): an `ENV` port would no longer take a
jack from another instance. `MORTAR` keeps `OUT` alone, what the user asked for.
