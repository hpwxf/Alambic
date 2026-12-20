# `CATALYST` — four trigger lanes from one pattern, with accents

`CATALYST` plays four lanes of triggers derived from one base pattern, in the
style of Noise Engineering's Multi Repetitor (journal/D-068).
`PRIME` picks the pattern in a bank; each lane turns it into its own by its
`FACTOR`; a hit is accented when the neighbouring lane hits too. Nothing is
drawn at random: the same settings always give the same groove, so CV on
`PRIME` and the factors moves through grooves you can find again. It sits in
the `TRIGGERS` column of the app menu, after `RATCHET`.

## Patching

| Port | Default jack | What it carries |
|---|---|---|
| `CLOCK` (input) | `TR1` | each rising edge reaches the next step |
| `RESET` (input) | `TR2` | a rising edge arms the lanes: the next clock plays step 1 |
| `TRG1` | the first free jack | lane 1's hits |
| `ACC1` | the next free jack | lane 1's accented hits alone: a sparser rhythm of its own, for a second sound, an accent input, or a filter to open |
| `TRG2`, `ACC2` to `TRG4`, `ACC4` | none | the same for lanes 2 to 4 |
| `LOOP` | none | step 1 of `PRIME`'s loop, to reset another app (`NOTES`'s `RESET`) |

A port is high, 5 V, from the clock's rising edge that reaches a step it
plays until the clock falls: a clock of 50 % gives gates of half a step, a
trigger clock gives triggers as short as its own. Every pulse ends before
the next edge, so another app reading the port sees each one (journal/D-048).

Lane 1 alone starts on the jacks, so that another app finds some left. The
routing page sends the others: `TRG2` to C, for instance. A jack taken is
freed first: the port that has it goes to `OFF`, then the one wanted takes it. Another app
reads any port without a cable, routed to a jack or not (journal/D-048). To
clock `NOTES` with lane 3, on `NOTES`'s routing page: `CLOCK <- n:TRG3`,
where `n` is `CATALYST`'s slot. With no clock in the rack, `CLOCK` reads the
module's, `CLKx4` for a step per sixteenth (README, *The module's clock*).

## Patterns and lanes

Every pattern of the three banks drawn step by step, the formulas of the
banks, the lanes and the accents, with examples: [the catalogue of
patterns](PATTERNS.md).

**The banks** (`BANK`). A pattern is a loop of 4 to 16 steps, some hit.

* `NUMERIC`, 72 patterns of 16 steps, built from the Numeric Repetitor's
  published rules: a hit on step 1, 4 to 7 hits, never two in a row, never
  more than 5 steps of silence, and the two halves always within two hits of
  each other, whichever step the loop starts from. The sparsest come first
  (four on the floor is pattern 1), then the more even before the less.
* `MOTHER`, 30 traditional patterns:
  * 1–4: four on the floor, the backbeat, the off-beats, a rock kick (16
    steps);
  * 5–10: the shiko, son clave, soukous, rumba clave, bossa nova and gahu
    timelines (16 steps);
  * 11–12: the fume-fume and the standard bell pattern, or bembé (12
    steps);
  * 13–15: the tresillo, the habanera and the cinquillo (8 steps);
  * 16–30, Euclidean rhythms of world music in the rotation they are played
    in (Toussaint, 2005): the cumbia or calypso (4 steps), the
    khafif-e-ramal (5), the York-Samai (6), the ruchenitza, a Bulgarian
    folk dance and the nawakhat (7), the Tuareg bendir (8), the aksak and
    the agsag-samai (9), two odd meters, 4 and 5 hits on 11, the Venda
    clapping and the Ashanti mpre bell (12), the samba and the
    Ngbaka-Maibo bell of the Central African Republic (16).
* `EUCLID`, 33 Euclidean rhythms: `k` hits spread as evenly as can be over
  16 steps (`k` from 1 to 15), then over 12 (1 to 11), then over 8 (1 to 7),
  each starting on a hit.

**Names.** A pattern with a name shows it in place of the label `PRIME`,
as `PRIME` and its input pick it now, even when the input hides the number;
a pattern without one leaves the label `PRIME`:

* `MOTHER`, every pattern: `FOUR ON FLOOR`, `BACKBEAT`, `OFF-BEATS`,
  `ROCK KICK`, `SHIKO`, `SON CLAVE`, `SOUKOUS`, `RUMBA CLAVE`, `BOSSA NOVA`,
  `GAHU`, `FUME-FUME`, `BEMBE`, `TRESILLO`, `HABANERA`, `CINQUILLO`,
  `CUMBIA`, `KHAFIF-E-RAMAL`, `YORK-SAMAI`, `RUCHENITZA`, `BULGARIAN`,
  `NAWAKHAT`, `TUAREG BENDIR`, `AKSAK`, `AGSAG-SAMAI`, `ZAPPA`,
  `MUSSORGSKY`, `VENDA CLAP`, `MPRE`, `SAMBA`, `NGBAKA-MAIBO`;
* `NUMERIC`, the eight that are a rotation of one of `MOTHER`'s, possibly
  in another rotation than the one it is played in: 1 `FOUR ON FLOOR`, 24
  `BOSSA NOVA`, 25 `GAHU`, 29 `RUMBA CLAVE`, 30 `SON CLAVE`, 36 `SHIKO`, 49
  `TRESILLO` (twice), 71 `SAMBA`;
* `EUCLID`, the nine rhythms Toussaint names on 16, 12 and 8 steps, and
  four on the floor, in the rotation `EUCLID` builds:
  `E(4,16)` `FOUR ON FLOOR`, `E(5,16)` `BOSSA NOVA`, `E(7,16)` `SAMBA`,
  `E(9,16)` `NGBAKA-MAIBO`, `E(4,12)` `FANDANGO`, `E(5,12)` `VENDA CLAP`,
  `E(7,12)` `MPRE`, `E(3,8)` `TRESILLO`, `E(5,8)` `CINQUILLO`,
  `E(7,8)` `TUAREG BENDIR`.

**The lanes.** Each lane takes `PRIME`'s pattern and changes it by its
`FACTOR`, 0 to 15, the way `MODIFY` says. `FACTOR 0` gives `PRIME` itself,
but on `MASK`'s lanes 3 and 4.

* `SHIFT`: the pattern delayed by `FACTOR` steps, round its loop.
* `MULT`: the pattern read as a binary number, step 1 its lowest digit,
  multiplied by `FACTOR + 1`. Doubling delays the pattern by a step without
  wrapping, so `FACTOR 1`, `3`, `7` and `15` slide it later and drop the hits
  past the end; an odd multiplier (`FACTOR` 0, 2, 4…) keeps step 1, and the
  carries add, move or remove the other hits.
* `MASK`: `MULT` on a part of the pattern, in the manner of the Numeric
  Repetitor's products: lanes 1 and 2 take it whole, lane 3 keeps steps 1–4
  and 9–12, lane 4 steps 1–2 and 13–16, then each is multiplied by
  `FACTOR + 1`. On a pattern shorter than 16 steps, the steps past its end
  are gone already.
* `SWAP`: the pattern `FACTOR` places further in the bank, round it.

Each lane loops on its own pattern's length: in `SWAP` over `MOTHER` or
`EUCLID`, lanes of different lengths drift apart and meet again, a
polymeter.

**Accents** (`ACCENT`). With `NEXT`, a hit of a lane is accented when the
next lane (the first, for lane 4) hits on the same step; with `PREV`, the
previous lane (the fourth, for lane 1). A lane is never accented on two hits
in a row: the hit after an accent is plain. `OFF`: no accent. With the
settings of the start, four lanes a step apart, no two lanes hit together:
the `ACC` ports stay low until a `FACTOR`, a pattern or `MODIFY` brings two
on one step.

## Settings

Two pages of four rows; the scroll bar left of the list shows which page
is on screen. The left encoder picks a row, stopping at the first and the
last; the right one changes it.

| Page | Row | Range | Default | What it does |
|---|---|---|---|---|
| 1 | `BANK` | `NUMERIC`, `MOTHER`, `EUCLID` | `NUMERIC` | where `PRIME` picks its pattern; `PRIME` comes down to the bank's last if it is past it |
| 1 | `PRIME` | 1 to the bank's size (72, 30, 33) | 1 | the base pattern |
| 1 | `MODIFY` | `SHIFT`, `MULT`, `MASK`, `SWAP` | `SHIFT` | how each `FACTOR` derives its lane |
| 1 | `ACCENT` | `OFF`, `NEXT`, `PREV` | `PREV` | which lane a lane's accents follow |
| 2 | `FACTOR 1` to `FACTOR 4` | 0–15 | 0, 1, 2, 3 | each lane's factor: at start, four lanes a step apart |

A change acts on the next step.

## CV inputs

Five settings take an input: `PRIME` (ten patterns a volt, `SET` 1 at 0 V,
held within the bank) and `FACTOR 1` to `FACTOR 4` (three a volt, `SET` 0 at
0 V). A right click on one opens its input submenu, shared with the other
apps (README, *Assigning an input*). They are read at each clock. No setting
has an input at start.

## The screen

* **Title bar**: `CATALYST`, `PRIME`'s step reached last out of its length
  (`06/16`; `--/16` while armed), and at the right the clock's tempo, as
  `RATCHET` shows it (`120 BPM`; `--- BPM` until two clocks give it).
* **Four rows of settings**, the selected one highlighted; at the right of
  a row, its input (`+CV1`), or a small ring for a setting that can take one
  and has none. On `PRIME`'s row, the pattern's name in place of the label,
  when it has one (*Names*).
* **The four lanes**, at the bottom, lane 1 on top: a cell per step of the
  lane's pattern, as the settings and their inputs make it now; a short bar
  on a hit, a full one on a hit accented the last time it played, a dot on a
  step without a hit; the step reached last in inverse video.

## Through the probe

The parameters are those of the table above, by name (`factor1`),
choices by name. `STEP` (`PRIME`'s, from 1) can be read; `RESET` is an
action.

```sh
cargo probe app catalyst
cargo probe set catalyst bank euclid
cargo probe route @1 acc1=off trg2=b  # CATALYST in slot 1
cargo probe act catalyst reset
```
