# Reviewing a lot

The brief for whoever reviews a lot before it closes: a new session of any agent, or a person, with no part in the
lot (journal/D-001, R6). Self-contained: read this, then the inputs, nothing else first.

## Inputs

* The lot's diff: `git diff master...<branch>`, or `git show <commit>`.
* The lot's row in the step plan (`docs/plan/etape-N-*.md`, in French): its content and "Fait quand".
* `AGENTS.md`, and the journal entries the diff cites.

Work outside a step has no row: its specification is the journal entries and revisions it adds, and its review is
recorded in its last commit's message (`AGENTS.md`).

## What to check

Skip what the tools already check: formatting, the lints, `pin_rule`, `unsafe_rule`, the image gate, the
journal's numbers (`cargo xtask adr check`). `cargo xtask ci` has passed.

1. **The lot does what its row says, and no more.** Every criterion has its test, or its Level 9 step in
   `TESTING.md` with the value to expect. Each test would fail without the change: it asserts the behaviour, not
   that the code runs. Work outside the row is either needed by it or flagged.
2. **Correctness.** The edges: an input at its rails, a jack unplugged (`oc_core::presence`), the encoders turned
   fast, a slot empty, the pool or the arena full, a patch from an older protocol. Units: millivolts in `i32`, raw
   codes at the backends, both analog stages inverting. Integer overflow in a `const` or on a 32-bit target.
3. **The rules no tool checks.**
   * Behaviour in `oc-core`, tested once; never duplicated per backend; `oc-firmware` wired to tested abstractions.
   * An applet keeps no CV assignment and no large buffer; a shared setting lives in `apps::common`.
   * Speed-critical code in `oc-dsp` or `oc-realtime`, never in `oc-core` or `oc-firmware`.
   * Doc comments say why; quantities are newtypes; a silenced lint has a true reason.
   * An applet's behaviour change updates its guide in the same commit.
4. **Decisions and records.** An architectural choice has its journal entry or revision, first file of the commit.
   `PLAN.md`, the progress file, `AGENTS.md`, `docs/agents/`, `TESTING.md` and the glossary follow what changed.

## The hardware part

For a lot touching `oc-board`, an `unsafe` module, the flash layout, the audio interrupt or the memory budget.

* **Pins**: a new pin is in `oc-board`'s table *and* a group; its direction and pad configuration match the
  schematic (`docs/hardware.md`). A wrong direction can damage the module.
* **`unsafe`**: each block's `SAFETY:` comment states an invariant that holds at that line, not a hope; nothing
  outside the module relies on more than it guarantees.
* **Flash**: nothing reaches the top 64 KiB from `0x601F_0000` but the settings and patches sectors, and never the
  last sector (`crates/oc-firmware/MEMORY.md`, journal/D-060). A write past the settings and patches sectors
  cannot brick the module (the HalfKay bootloader, on a chip of its own, always flashes it again), but it destroys
  Teensyduino's restore program in the last sector, the image the 15-second press on PROGRAM writes back.
* **The audio interrupt**: no allocation, no lock it can wait on, no work proportional to anything but a sample;
  its cost measured against its period (`docs/agents/firmware.md`), the figure in the progress file.
* **Memory and stack**: the arena not exceeded; `cargo xtask size` and the stack estimate read before and after,
  their change explained.
* **On the module**: the Level 9 steps the lot needs are named, with what to expect, before it is flashed.

## The report

One line per finding: `path:line`, what is wrong, the input or state that shows it, and its weight:

* **blocking**: a wrong result, a hardware risk, a broken rule, a criterion not checked; fixed before the lot closes;
* **to fix**: a real defect of small consequence; fixed in the lot, or recorded as a reserve with its reason;
* **remark**: a suggestion; the author decides.

No praise, no summary of the diff. An empty report is a valid result: say what was checked.
