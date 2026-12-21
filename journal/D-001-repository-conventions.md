# D-001 — Repository conventions: `PLAN.md` as an index, `docs/plan/`, the journal, language, definition of done

| | |
|---|---|
| **Identifier** | D-001 |
| **Date** | 2026-12-21 (last revision, [R-new-fold](#r-new-fold)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | the commit opening the journal (D-001 to D-023); revisions: see [R1](#r1) to [R3](#r3); [R5](#r5): `c58d36c` (entry), `17a1a20` (`PLAN.md` slimmed), `6b190f6` (plans of finished steps removed), PR #65; `4469ca9` ([R6](#r6)), `543460b` ([R7](#r7)); [R8](#r8): the change adding `cargo xtask adr`; [R-new-fold](#r-new-fold): branch `panel-fixes` |

## 1. Context

On 2026-11-16 the repository had 24 commits, written in successive assistant sessions (Junie in August, Claude in
September) that shared no context. Continuity rested on four unrelated supports:

* `.junie/plans/oc-rust-firmware-foundation.md`: the foundation plan, in French, with its "Key Decisions" and its
  deviations (no `memory.x`, no `flip-link`, Renode not done). `AGENTS.md` named it as the place for "the historical
  rationale for every decision";
* `AGENTS.md`, `TESTING.md`, `README.md`, `crates/oc-firmware/MEMORY.md`: technical documentation in English,
  current on some points and stale on others (see D-011, D-015);
* commit messages, some closely argued (`a839a03`, `8bdd9bc`), others one line long;
* files **excluded from git** by `.git/info/exclude`: `HARDWARE.md`, `TODO.md` and a second plan,
  `.junie/plans/isr-16khz-dual-rate.md`, which held the next architectural decision (D-023).

None of them answered "why this choice, against what, and what would call it into question". The sibling
repositories `make_sound` (D-001) and `slidekit` (D-002, D-016) had already paid for that question.

Needs that appeared later:

* `AGENTS.md` grew to 446 lines, loaded in every agent session ([R2](#r2)).
* The journal's entries became long to read, for a person and for a model's context, because each revision was
  appended to a text that it contradicted ([R3](#r3)).
* `PLAN.md` grew back to 51 KB, read first in every session: two fifths a table of the decisions taken that copied
  the journal's index, a quarter step summaries that copied the progress files, and the tables of steps in progress
  kept every lot done ([R5](#r5)).
* A lot's acceptance was prose that the agent who wrote the code checked and reported; nothing replayed it, and no
  one else read the lot before it closed, though a lot may drive a pin, write the flash or run in the audio
  interrupt ([R6](#r6)).
* Several lines of work run at once, on branches, in worktrees and on GitHub's pull requests; journal numbers were
  taken at writing time on each, with nothing to coordinate them ([R6](#r6)).
* The record of lines on `master` stayed empty while lines were open, and renumbering on rebase was done by hand:
  `CONTOUR`'s revision of D-038 had to become R16 when `master` took R15, its citations found one by one in eleven
  files ([R8](#r8)).

## 2. Options considered

**Where decisions live:**

* **A** — keep what exists: the Junie plan as the memory of decisions, `AGENTS.md` as the reference. Nothing to
  write, but the Junie plan is a frozen delivery document (its steps are ticked): it cannot take later decisions
  or their revisions.
* **B** — a single `PLAN.md` that absorbs everything. Simple, but `slidekit` had to split it at 89 KB
  (slidekit/D-016).
* **C** — `make_sound`'s final layout: `PLAN.md` reduced to an **index**, detail under `docs/plan/`, trade-offs in
  `journal/`, earlier entries rebuilt and marked as such (`slidekit`'s method).

**Where agent instructions live:**

* everything in `AGENTS.md`;
* `AGENTS.md` reduced to what every task needs, the detail per domain in appendices it routes ([R2](#r2));
* the architecture moved to `docs/plan/architecture.md`, `AGENTS.md` reduced to the pitfalls.

**What `PLAN.md` carries** ([R5](#r5)):

* map, summaries, current steps whole, and a table of the decisions taken, kept in sync with the journal's index;
* map, one short line per step, and only the lots still pending; the decisions listed by the journal's index alone,
  the done lots and the long summaries in the progress files.

**How an entry carries its revisions:**

* dated sections appended after the initial text, which stays as written;
* the text in force consolidated at the top, the revisions as short dated sections after it ([R3](#r3)).

**The journal's language:**

* French, like the other working documents;
* English, like the code and `AGENTS.md` ([R3](#r3)).

**How a lot proves it is done** ([R6](#r6)):

* its author checks the criteria and reports them with the commands' output;
* each criterion a test can express becomes a test written before the code; the others name their check, a step
  of `TESTING.md`'s Level 9 for the module.

**Who reads a lot before it closes** ([R6](#r6)):

* its author, then the user at the end of the step;
* someone with no part in it (a fresh agent session or a person), with a written brief that has a hardware part.

**Parallel lines** ([R6](#r6)):

* coordinated by conversation, journal numbers taken when written;
* recorded on `master` (`PLAN.md`, "En cours"), `master` first;
* read from the repository itself (branches, pull requests, diffs), `master` first ([R8](#r8)).

**Naming entries written on parallel lines** ([R8](#r8)):

* the next number on `master`, renumbered by hand on rebase when another line took it;
* a number reserved on `master` in advance;
* dates or slugs in place of numbers;
* a provisional identifier on the line, numbered by a tool when the line lands (the sibling repository `home3d`'s
  `cargo xtask adr`).

## 3. Decision

**Option C**, with the following conventions.

**Documents:**

* `PLAN.md` is the entry point that `AGENTS.md` imposes ([R5](#r5)): the map, one short line per step, and for each
  step in progress its pending lots only. It lists no decision: the index of `journal/README.md` is the one list of
  the decisions in force.
* `docs/plan/roadmap.md` holds the steps to come and the open questions ([R5](#r5)).
* `docs/plan/avancement/etape-N.md` records what was done, measured and corrected, for each step: its summary, and
  each lot once done, moved there from `PLAN.md` while the step is still in progress ([R5](#r5)).
* A file `docs/plan/etape-N-*.md` opens each step and lives only while it is open: at its close, what still holds
  goes to the ADR, the applet's guide or the progress file, and the plan is removed; git keeps it ([R5](#r5)).
* `docs/hardware.md` is the hardware guide ([R1](#r1)). It separates the principle, the specification (data
  sheets, reference manual), this module (assembly and measurements) and the firmware.

**Agent instructions:**

* `AGENTS.md` is the **single source of truth** for every agent (Claude Code, Junie, …).
* `CLAUDE.md` is not tracked by git: a local file that imports `AGENTS.md` and adds Claude Code notes only.
* `AGENTS.md` holds rules and routes, never state ([R7](#r7)): what is not verified yet is a reserve in
  `docs/plan/roadmap.md`, which `AGENTS.md` sends to.
* `AGENTS.md` keeps what every task needs: where to read, working rules, common commands, rules easy to break,
  style ([R2](#r2)).
* The detail per domain lives in English appendices that `AGENTS.md` routes: `docs/agents/firmware.md`,
  `docs/agents/code-map.md`, `docs/agents/tools.md` ([R2](#r2)). They refer to module docs rather than copy them.
* No measurement goes in these files; measurements go in `docs/plan/avancement/`.

**Assistant plans:** the foundation plan stays as step 0's plan. An assistant plan that carries an architectural
decision must be **tracked by git**.

**The journal** ([R3](#r3)):

* each entry gives the text in force first (fields 1 to 5), then its revisions under `## Revisions`;
* an entry does not say who proposed what; an option defended then rejected is listed and its rejection argued;
* the format is in `journal/README.md`.

**Language** ([R3](#r3)):

* English: code, comments, commit messages, `README.md`, `AGENTS.md`, `docs/agents/`, `TESTING.md`, and
  `journal/`;
* French: `PLAN.md`, `docs/plan/`, `docs/hardware.md`;
* the entries written in French before 2026-12-06 were all moved to English on 2026-12-06 ([R4](#r4)).

**Acceptance and review** ([R6](#r6)): each lot of a step plan says, per criterion, the test that checks it or the
check that stands in, a step of `TESTING.md`'s Level 9 on the module with the value to expect; the tests come
first and are seen failing. Before a lot closes, someone with no part in it reviews its diff with the brief of
`docs/agents/review.md`, whose hardware part applies to any lot touching `oc-board`, an `unsafe` module, the flash
layout, the audio interrupt or the memory budget. Findings are fixed, or recorded as reserves in the step's progress
file; work outside a step records its review in its last commit's message before the journal's numbering, and in
its pull request ([R8](#r8)), and a reserve
still open goes in `docs/plan/roadmap.md`.

**Parallel lines** ([R6](#r6), [R8](#r8)): a line is a branch from `master`, wherever it is
worked (a worktree, another machine, a pull request). Open lines are read from the repository (branches, pull
requests, diffs). `master` has priority: a
line rebases onto it (onto `origin/master` when worked elsewhere) before landing and adopts its rules. On a line, a
new entry is `D-new-<slug>` and a new revision of an entry on `master` is `R-new-<word>`, unique in the tree; once
rebased, the line runs `cargo xtask adr land`, which numbers them after `master`'s and rewrites every citation, and
`cargo xtask adr check`, a step of the definition of done (D-017), refuses them bound for `master`. A new entry may
take revisions of its own while the line lives, its text in force kept the last; `adr land` drops them, their
citations and the status `revised`, so that the entry lands as one decision, its `R0` kept true to it by the line;
their states stay in the line's commits. `adr check` refuses a link to a revision's anchor its entry does not define
([R-new-fold](#r-new-fold)).

**Definition of done:** the lot's acceptance tests pass, it has been reviewed ([R6](#r6)), and the CI commands pass
locally — **exactly what CI replays** (D-017). Any difference between the local command and the CI command is a
defect.

**Recorded deviations:** when the implementation contradicts a plan or a decision, the plan is corrected and the
ADR revised in the same commit.

## 4. Why

* **C rather than A.** The Junie plan cannot receive later decisions nor their revisions.
* **C rather than B.** A single plan grows until it must be split, as in `slidekit`.
* **`AGENTS.md` as the single source of truth.** Several agents work on the repository; a rule kept only in one
  tool's file is invisible to the others.
* **Appendices rather than a single `AGENTS.md`** ([R2](#r2)). `AGENTS.md` is loaded in every session. At 446 lines
  it repeated the code, `PLAN.md` and itself, and carried stale measurements. The cause was size, not a
  contradiction with the journal, so `docs/plan/architecture.md` was not needed.
* **The text in force first** ([R3](#r3)). Reading an entry should not mean replaying its revisions. A model judging
  the current code reads fields 1 to 5 only.
* **A slim `PLAN.md`** ([R5](#r5)). It is read first, every session; whatever it copies from the journal or the
  progress files costs context and must be kept in step by hand, which had already drifted.
* **No state in `AGENTS.md`** ([R7](#r7)). Its "Not done yet" section said the full list was in `PLAN.md`'s reserves,
  which `PLAN.md` no longer kept after [R5](#r5): state copied into a rules file goes stale unseen.
* **Tests written first rather than criteria reported** ([R6](#r6)). A report holds for the session that wrote it;
  a test holds for every later change. On the module, where a test cannot reach, a named Level 9 step with its
  expected value is the next best thing: it can be replayed.
* **A fresh reviewer rather than the author alone** ([R6](#r6)). The author reads what it meant to write. A wrong
  pin direction can damage the module, a write past the reserved flash can brick it, an interrupt that runs late
  clicks; a second reading with a brief that names them is cheap next to that.
* **Lines read from the repository rather than coordinated by conversation** ([R6](#r6),
  [R8](#r8)). A session on another branch or another machine sees neither the conversation nor
  another session's memory; it sees the repository.
* **Read from branches and pull requests rather than recorded on `master`** ([R8](#r8)). A record
  kept by hand is stale as soon as a line lives elsewhere (the table stayed empty while lines were open), costs a
  commit on `master` per line opened or closed, and makes an experimental line announce itself; branches, pull
  requests and diffs are always current.
* **Provisional identifiers numbered on landing rather than numbers taken early** ([R8](#r8)). A
  number taken on a line collides with another line's, for entries and for revisions of one entry alike;
  renumbering by hand misses citations, and an abandoned line leaves a gap. A token unique in the tree is renumbered
  by plain substitution, once, by the line that lands. Reserving numbers would need a commit on `master` per entry;
  dates or slugs would need no step, but lose the short identifiers the code and documents cite.
* **A new entry lands without its own revisions rather than with them** ([R-new-fold](#r-new-fold)). Its revisions
  record the line's drafts, not changes to a decision `master` held: `master` never saw them, and the line's commits
  keep them. Dropped by hand, a citation would be missed; `adr land` drops them all, and refuses a sentence it cannot
  rewrite alone.
* **The journal in English** ([R3](#r3)). The journal is read mostly next to the code and `AGENTS.md`, which are in
  English. English also costs a model fewer tokens than French for the same content.

## 5. What would change our mind

* A step that ends without a progress file, or an architectural decision committed without a journal entry: the
  convention is not kept, and must be simplified rather than left to rot.
* `AGENTS.md` and the journal contradicting each other: move the architecture to `docs/plan/architecture.md` and
  reduce `AGENTS.md` to the pitfalls.
* An agent breaking a rule that now lives only in an appendix: move it back into `AGENTS.md`.
* An appendix that drifts from the code: reduce it to references to the module docs.
* A consolidated text that drifts from what its revisions say: write revisions as full sections again.
* Reviews that find nothing over several lots, or acceptance tests rewritten by most later lots: narrow the brief,
  or test the criterion rather than the code ([R6](#r6)).
* Two lines rewriting the same area unawares, more than once: record the lines again, as draft pull requests at
  least ([R8](#r8)).
* `PLAN.md` growing past about 15 KB again, or a session that needed a decision `PLAN.md` no longer names: look at
  what it copies again, or give it back a short list of pointers to the journal.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision

* Option C, with the conventions above for documents, agent instructions, assistant plans and the definition of
  done.
* Language: working documents (`PLAN.md`, `docs/plan/`, `journal/`) in French; code, comments, commit messages,
  `README.md`, `AGENTS.md`, `TESTING.md` in English.
* The ADR format comes from `make_sound/journal/README.md` (five fields, precedence rule), with the retrospective
  section of `slidekit/journal/README.md` and an added "open points (review)" section. Field 3 was then "What the
  assistant proposed".

<a id="r1"></a>

### R1 — 2026-11-18: `HARDWARE.md` tracked as `docs/hardware.md`

* The hardware guide, until then an untracked local file, becomes `docs/hardware.md`, in French like the other
  working documents.
* The generic part of the old file (RTIC examples, Linux / embedded table, "external ADCs") is not kept: it did not
  describe this module.

<a id="r2"></a>

### R2 — 2026-11-20: `AGENTS.md` reduced, detail in `docs/agents/`

* `AGENTS.md` went from 446 lines to what every task needs.
* The detail per domain moved to `docs/agents/firmware.md`, `docs/agents/code-map.md` and `docs/agents/tools.md`.

<a id="r3"></a>

### R3 — 2026-12-06: the journal in English, the text in force first

* Entries give the consolidated text in force first, then short dated revisions under `## Revisions`, each with an
  explicit anchor that the text refers to.
* Field 3 "What the assistant proposed" is removed; fields become Context, Options considered, Decision, Why, What
  would change our mind.
* `journal/` moves to English, with a glossary for the terms carried over from French, `docs/GLOSSARY.md` since D-063.
* The index in `journal/README.md` describes the decisions in force only.
* First entry in the new format: D-001; D-027 and D-047 follow.

<a id="r4"></a>

### R4 — 2026-12-06: every entry in the new format

* D-002 to D-062 are consolidated and translated in step 22 (lot 22e), one commit per entry; each drift found against
  the code is a revision marked "recorded on consolidation".
* No entry is in French any more: the transition paragraph of `journal/README.md` becomes a note on the history.

<a id="r5"></a>

### R5 — 2026-12-06: `PLAN.md` slimmed

* `PLAN.md` was 51 KB: the decisions table 21 KB, the step summaries 12 KB, the map 5 KB, the steps in progress
  12 KB, most of it copied from the journal's index or the progress files.
* The "Décisions actées" table is removed; `journal/README.md`'s index is the one list of decisions in force, and
  `AGENTS.md` no longer asks to keep the two in sync.
* Each step keeps one short line; its long summary moves to the top of its progress file (`## Bilan`).
* A step in progress lists only its pending lots; a lot done moves to the step's progress file, opened at the first
  one (`etape-17.md`, `etape-19.md` created for it).
* The map groups the plans of finished steps in one line.
* The plans of finished steps are removed, as is the review of 2026-11-16 (each of its points was already in the
  "Open points" of its ADR): they described an intent the ADRs' revisions, the guides and the progress files had
  overtaken (`MELODY`'s plan still had `PROB`, `RANGE`, `REPEAT`). The measurements and reserves only they held
  moved to the progress files; the step 7 report moved to `avancement/`; `roadmap.md` keeps only what is to come. The persistent-panic note, prepared but not decided, became issue #64.

<a id="r6"></a>

### R6 — 2026-12-07: acceptance tests, fresh reviews, parallel lines

* Each lot's acceptance names its test, or its Level 9 step; the tests are written first and seen failing.
* Before a lot closes, someone with no part in it reviews it with `docs/agents/review.md`, which has a hardware part.
  Findings are fixed or recorded as reserves; outside a step, the review goes in the last commit's message.
* Parallel lines are recorded on `master` (`PLAN.md`, "En cours"); `master` has priority; journal numbers are settled
  on landing. Taken from the conventions of the sibling repository `home3d`, written there on 2026-12-07.

<a id="r7"></a>

### R7 — 2026-12-07: no state in `AGENTS.md`

* The "Not done yet" section of `AGENTS.md` moves to `docs/plan/roadmap.md` ("Réserves ouvertes"); `AGENTS.md` keeps
  the rule (never assume what is not verified) and where to read the list. Its claim that `PLAN.md` held every step's
  reserves had been false since [R5](#r5).
* The out-of-step progress files stay: their measurements and reserves are cited by D-038, D-040, D-055 to D-057,
  `TESTING.md` and the code. Work outside a step now records its review in its commit messages ([R6](#r6)).

<a id="r8"></a>

### R8 — 2026-12-13: lines read from the repository, entries numbered on landing

* The "En cours" table on `master` is dropped: it stayed empty while lines were open, and made an experimental line
  announce itself. Open lines are read from branches, pull requests and diffs.
* A line names its new entries `D-new-<slug>` and its new revisions of entries on `master` `R-new-<word>`;
  `cargo xtask adr land` numbers them once the line is rebased, and rewrites every citation. `cargo xtask adr check`
  joins the definition of done (D-017). Taken from the sibling repository `slidekit`, where it was written and
  reviewed on 2026-12-08: `xtask/src/repo.rs` as is, `xtask/src/adr.rs` but for its journal references and the
  path of `workspace_root`. `home3d`'s copy adds support for `jj`, which this repository does not use.
* The numbering is the line's last change, so a review outside a step goes in the commit before it, and in the pull
  request.
* Prompted by `CONTOUR`'s line, whose revision of D-038 had to be renumbered by hand when `master` took its number.

<a id="r-new-fold"></a>

### R-new-fold — 2026-12-21: a new entry lands without its own revisions

* A new entry revised on its line (`R1`, `R2`…, while the line lived) lands with its text in force alone: `cargo xtask
  adr land` drops what follows its first own revision, every citation of them (the links `[R2](#r2)` and
  `D-new-<slug>.md#r2`, the mentions `D-new-<slug>, R2`, `'s R2`, `(R2)`), and the status `revised`, in the entry and
  in its index row; it refuses a sentence it cannot rewrite alone (several revisions cited at once, a bare `R2` in
  the entry), naming it. The line keeps `R0` true to the decision as it lands; the drafts stay in the
  line's commits.
* `cargo xtask adr check` refuses a link to a revision's anchor that its entry does not define, which a revision
  dropped or renumbered by hand would leave.
* Asked for on `panel-fixes`, whose page `VERSION` took two revisions before landing: they described the line's
  drafts, not a decision `master` held.
* Tests: `xtask/src/adr.rs` (`landing_drops_a_new_entrys_own_revisions_and_their_citations`,
  `landing_refuses_a_citation_of_an_own_revision_it_cannot_drop`, `landing_reads_a_link_inside_another`,
  `a_link_to_an_anchor_its_entry_does_not_define_is_a_breach`).
