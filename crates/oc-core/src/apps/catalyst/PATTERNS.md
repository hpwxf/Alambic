# `CATALYST` — the patterns, the lanes and the accents

Every pattern of the three banks, how each lane derives its own, and how
the accents fall (journal/D-new-catalyst-applet; how to use the applet: its
guide, [`README.md`](README.md)). The tables and the examples are written
from the code by a test, `crates/oc-core/tests/catalyst_patterns.rs`: they
show what the module plays.

## Reading the drawings

A pattern is drawn one character per step, step 1 at the left:

| Sign | Step |
|---|---|
| `■` | a hit |
| `◆` | a hit accented, in the examples with accents |
| `·` | no hit |
| `│` | between two groups of steps: four on 16 and 8 steps, three on 12; none on the other lengths |

So four on the floor is `■···│■···│■···│■···`. *Hits on* counts the steps
from 1; *Intervals* gives the steps from each hit to the next, round the
loop (four on the floor: `4-4-4-4`).

## Formulas

A pattern of `n` steps is a number of `n` bits, bit `i` for step `i + 1`:
step 1 is the lowest bit, `1`, step 2 the next, `2`, step 3 `4`, and so on.
Four on the floor is `0x1111`.

### The banks

* **`NUMERIC`**: every 16-step pattern `p` such that
  * step 1 hits: `p & 1 = 1`;
  * it has 4 to 7 hits;
  * round the loop, two hits are 2 to 6 steps apart: never two in a row,
    never more than 5 steps of silence;
  * in each of its 16 rotations, the first eight steps and the last eight
    hold numbers of hits within 2 of each other;

  then, of each set of rotations of one pattern, the one with the smallest
  value that still hits on step 1. They are ordered by number of hits, then
  by the sum of the squares of their intervals (the most even first), then
  by value. These are the Numeric Repetitor's published rules; the table
  is ours.
* **`EUCLID`**: `E(k, n)`, `k` hits spread as evenly as can be over `n`
  steps, hits on the steps `i` (from 0) where `i·k mod n < k`. Two hits
  are always `⌊n/k⌋` or `⌈n/k⌉` steps apart, and step 1 always hits. The
  bank holds `n` = 16, then 12, then 8, `k` from 1 to `n − 1`.
* **`MOTHER`**: patterns played in traditional music, as they are played:
  four Western ones; the six 16-step timelines of the clave family; two
  12-step bell patterns; three 8-step Afro-Cuban cells; fifteen Euclidean
  rhythms of world music, each in the rotation it is played in, after
  G. Toussaint, *The Euclidean Algorithm Generates Traditional Musical
  Rhythms* (2005).

### The lanes

Lane `j` (1 to 4) takes `PRIME`'s pattern `p` of `n` steps and its own
`FACTOR`, `f` from 0 to 15. In these formulas the steps count from 0: step
`s` is bit `s`, and the drawings' step 1 is `s = 0`.

| `MODIFY` | Lane `j` | `FACTOR 0` |
|---|---|---|
| `SHIFT` | step `s` plays what `p` plays on step `(s − f) mod n`: `p` delayed by `f` steps, round the loop | `p` |
| `MULT` | `p × (f + 1) mod 2ⁿ`. When `f + 1` is a power of two (`FACTOR` 1, 3, 7, 15), `p` is delayed without wrapping, the hits past the end lost. When `f + 1` is odd (`FACTOR` even), step 1 stays; the carries add, move or remove the other hits | `p` |
| `SWAP` | the pattern `f` places after `PRIME` in its bank, round the bank | `p` |
| `PRODUCT` | `(p & mⱼ) × (f + 1) mod 2ⁿ`, with `m₁ = m₂ = 0xFFFF` (the whole pattern), `m₃ = 0x0F0F` (steps 1–4 and 9–12), `m₄ = 0xF003` (steps 1–2 and 13–16); on a shorter pattern, the mask's steps past its end keep nothing (`m₄` keeps steps 1–2 alone of an 8- or 12-step pattern) | `p` on lanes 1 and 2, the masked part on 3 and 4 |

Each lane loops on its own pattern's length: on clock `c` (from 0 after a
reset) a lane of `n` steps plays its step `c mod n`. The counter wraps at
720 720, the least common multiple of 1 to 16, so no lane of any length
skips a step. `LOOP` fires when `c mod n` is 0 for `PRIME`'s pattern.

### The accents

With `ACCENT NEXT`, lane `j`'s neighbour is lane `j + 1` (lane 1 after lane
4); with `PREV`, lane `j − 1` (lane 4 before lane 1). A hit of lane `j` is
accented when its neighbour hits on the same clock, unless lane `j`'s own
last hit was accented: never two accents in a row on a lane.

## Examples

### The four modes

<!-- BEGIN GENERATED modes -->
`PRIME` is `MOTHER` 6 (`SON CLAVE`), `FACTOR` 0, 1, 2 and 3.

`SHIFT`:

```text
lane 1  FACTOR  0  ■··■│··■·│··■·│■···
lane 2  FACTOR  1  ·■··│■··■│···■│·■··
lane 3  FACTOR  2  ··■·│·■··│■···│■·■·
lane 4  FACTOR  3  ···■│··■·│·■··│·■·■
```

`MULT`:

```text
lane 1  FACTOR  0  ■··■│··■·│··■·│■···
lane 2  FACTOR  1  ·■··│■··■│···■│·■··
lane 3  FACTOR  2  ■■·■│■·■■│··■■│■■··
lane 4  FACTOR  3  ··■·│·■··│■···│■·■·
```

`SWAP`:

```text
lane 1  FACTOR  0  ■··■│··■·│··■·│■···
lane 2  FACTOR  1  ■··■│··■·│··■■│····
lane 3  FACTOR  2  ■··■│···■│··■·│■···
lane 4  FACTOR  3  ■··■│··■·│··■·│·■··
```

`PRODUCT`:

```text
lane 1  FACTOR  0  ■··■│··■·│··■·│■···
lane 2  FACTOR  1  ·■··│■··■│···■│·■··
lane 3  FACTOR  2  ■■·■│■···│··■■│····
lane 4  FACTOR  3  ··■·│····│····│··■·
```
<!-- END GENERATED -->

### Accents

`MOTHER` 1, `SWAP`, `FACTOR` 0, 1, 2 and 3, `ACCENT PREV`, after one pass
of 16 clocks. Lane 2's backbeat meets lane 1's four on the floor on step 5,
accented; it meets it again on step 13 but stays plain, its last hit having
been accented. Lane 4's kick meets lane 3's off-beat on step 11. Lane 1
meets lane 4 on steps 1 and 9, accented both times: its hits on 5 between
them were plain.

<!-- BEGIN GENERATED accents -->
```text
lane 1  FOUR ON FLOOR ◆···│■···│◆···│■···
lane 2  BACKBEAT      ····│◆···│····│■···
lane 3  OFF-BEATS     ··■·│··■·│··■·│··■·
lane 4  ROCK KICK     ■···│····│■·◆·│····
```
<!-- END GENERATED -->

## The banks, pattern by pattern

A name in the `NUMERIC` and `EUCLID` tables is that of a rhythm the
pattern is a rotation of: the same hits round the loop, possibly started
from another one than where the rhythm is played from (`NUMERIC` 24 and
`MOTHER` 9, both `BOSSA NOVA`). `MOTHER` holds each in the rotation it is played
in.

## `NUMERIC`

<!-- BEGIN GENERATED numeric -->
| `PRIME` | Name | Steps | Pattern | Hits on | Intervals |
|---:|---|---:|---|---|---|
| 1 | `FOUR ON FLOOR` | 16 | `■···│■···│■···│■···` | 1 5 9 13 | 4-4-4-4 |
| 2 |  | 16 | `■··■│···■│···■│····` | 1 4 8 12 | 3-4-4-5 |
| 3 |  | 16 | `■···│■··■│···■│····` | 1 5 8 12 | 4-3-4-5 |
| 4 |  | 16 | `■···│■···│■··■│····` | 1 5 9 12 | 4-4-3-5 |
| 5 |  | 16 | `■··■│··■·│···■│····` | 1 4 7 12 | 3-3-5-5 |
| 6 |  | 16 | `■··■│····│■··■│····` | 1 4 9 12 | 3-5-3-5 |
| 7 |  | 16 | `■··■│··■·│··■·│····` | 1 4 7 11 | 3-3-4-6 |
| 8 |  | 16 | `■··■│···■│··■·│····` | 1 4 8 11 | 3-4-3-6 |
| 9 |  | 16 | `■···│■··■│··■·│····` | 1 5 8 11 | 4-3-3-6 |
| 10 |  | 16 | `■·■·│··■·│···■│····` | 1 3 7 12 | 2-4-5-5 |
| 11 |  | 16 | `■···│■·■·│···■│····` | 1 5 7 12 | 4-2-5-5 |
| 12 |  | 16 | `■·■·│···■│···■│····` | 1 3 8 12 | 2-5-4-5 |
| 13 |  | 16 | `■·■·│··■·│··■·│····` | 1 3 7 11 | 2-4-4-6 |
| 14 |  | 16 | `■···│■·■·│··■·│····` | 1 5 7 11 | 4-2-4-6 |
| 15 |  | 16 | `■···│■···│■·■·│····` | 1 5 9 11 | 4-4-2-6 |
| 16 |  | 16 | `■·■·│·■··│··■·│····` | 1 3 6 11 | 2-3-5-6 |
| 17 |  | 16 | `■··■│·■··│··■·│····` | 1 4 6 11 | 3-2-5-6 |
| 18 |  | 16 | `■·■·│···■│··■·│····` | 1 3 8 11 | 2-5-3-6 |
| 19 |  | 16 | `■···│·■·■│··■·│····` | 1 6 8 11 | 5-2-3-6 |
| 20 |  | 16 | `■··■│····│■·■·│····` | 1 4 9 11 | 3-5-2-6 |
| 21 |  | 16 | `■···│·■··│■·■·│····` | 1 6 9 11 | 5-3-2-6 |
| 22 |  | 16 | `■·■·│■···│··■·│····` | 1 3 5 11 | 2-2-6-6 |
| 23 |  | 16 | `■·■·│····│■·■·│····` | 1 3 9 11 | 2-6-2-6 |
| 24 | `BOSSA NOVA` | 16 | `■··■│··■·│·■··│■···` | 1 4 7 10 13 | 3-3-3-3-4 |
| 25 | `GAHU` | 16 | `■·■·│·■··│■···│■···` | 1 3 6 9 13 | 2-3-3-4-4 |
| 26 |  | 16 | `■··■│·■··│■···│■···` | 1 4 6 9 13 | 3-2-3-4-4 |
| 27 |  | 16 | `■··■│··■·│■···│■···` | 1 4 7 9 13 | 3-3-2-4-4 |
| 28 |  | 16 | `■·■·│·■··│·■··│■···` | 1 3 6 10 13 | 2-3-4-3-4 |
| 29 | `RUMBA CLAVE` | 16 | `■··■│·■··│·■··│■···` | 1 4 6 10 13 | 3-2-4-3-4 |
| 30 | `SON CLAVE` | 16 | `■·■·│··■·│·■··│■···` | 1 3 7 10 13 | 2-4-3-3-4 |
| 31 |  | 16 | `■·■·│·■··│■··■│····` | 1 3 6 9 12 | 2-3-3-3-5 |
| 32 |  | 16 | `■··■│·■··│■··■│····` | 1 4 6 9 12 | 3-2-3-3-5 |
| 33 |  | 16 | `■··■│··■·│■··■│····` | 1 4 7 9 12 | 3-3-2-3-5 |
| 34 |  | 16 | `■··■│··■·│·■·■│····` | 1 4 7 10 12 | 3-3-3-2-5 |
| 35 |  | 16 | `■·■·│■···│■···│■···` | 1 3 5 9 13 | 2-2-4-4-4 |
| 36 | `SHIKO` | 16 | `■·■·│··■·│■···│■···` | 1 3 7 9 13 | 2-4-2-4-4 |
| 37 |  | 16 | `■·■·│■···│■··■│····` | 1 3 5 9 12 | 2-2-4-3-5 |
| 38 |  | 16 | `■·■·│··■·│■··■│····` | 1 3 7 9 12 | 2-4-2-3-5 |
| 39 |  | 16 | `■·■·│·■··│·■·■│····` | 1 3 6 10 12 | 2-3-4-2-5 |
| 40 |  | 16 | `■··■│·■··│·■·■│····` | 1 4 6 10 12 | 3-2-4-2-5 |
| 41 |  | 16 | `■·■·│··■·│·■·■│····` | 1 3 7 10 12 | 2-4-3-2-5 |
| 42 |  | 16 | `■··■│···■│·■·■│····` | 1 4 8 10 12 | 3-4-2-2-5 |
| 43 |  | 16 | `■·■·│·■··│■·■·│····` | 1 3 6 9 11 | 2-3-3-2-6 |
| 44 |  | 16 | `■·■·│■···│·■·■│····` | 1 3 5 10 12 | 2-2-5-2-5 |
| 45 |  | 16 | `■·■·│■···│■·■·│····` | 1 3 5 9 11 | 2-2-4-2-6 |
| 46 |  | 16 | `■·■·│··■·│■·■·│····` | 1 3 7 9 11 | 2-4-2-2-6 |
| 47 |  | 16 | `■·■·│■··■│··■·│·■··` | 1 3 5 8 11 14 | 2-2-3-3-3-3 |
| 48 |  | 16 | `■·■·│·■·■│··■·│·■··` | 1 3 6 8 11 14 | 2-3-2-3-3-3 |
| 49 | `TRESILLO` | 16 | `■·■·│·■··│■·■·│·■··` | 1 3 6 9 11 14 | 2-3-3-2-3-3 |
| 50 |  | 16 | `■·■·│■·■·│·■··│■···` | 1 3 5 7 10 13 | 2-2-2-3-3-4 |
| 51 |  | 16 | `■·■·│■··■│·■··│■···` | 1 3 5 8 10 13 | 2-2-3-2-3-4 |
| 52 |  | 16 | `■·■·│·■·■│·■··│■···` | 1 3 6 8 10 13 | 2-3-2-2-3-4 |
| 53 |  | 16 | `■··■│·■·■│·■··│■···` | 1 4 6 8 10 13 | 3-2-2-2-3-4 |
| 54 |  | 16 | `■·■·│■··■│··■·│■···` | 1 3 5 8 11 13 | 2-2-3-3-2-4 |
| 55 |  | 16 | `■·■·│·■·■│··■·│■···` | 1 3 6 8 11 13 | 2-3-2-3-2-4 |
| 56 |  | 16 | `■··■│·■·■│··■·│■···` | 1 4 6 8 11 13 | 3-2-2-3-2-4 |
| 57 |  | 16 | `■·■·│·■··│■·■·│■···` | 1 3 6 9 11 13 | 2-3-3-2-2-4 |
| 58 |  | 16 | `■··■│·■··│■·■·│■···` | 1 4 6 9 11 13 | 3-2-3-2-2-4 |
| 59 |  | 16 | `■··■│··■·│■·■·│■···` | 1 4 7 9 11 13 | 3-3-2-2-2-4 |
| 60 |  | 16 | `■·■·│■·■·│■···│■···` | 1 3 5 7 9 13 | 2-2-2-2-4-4 |
| 61 |  | 16 | `■·■·│■·■·│··■·│■···` | 1 3 5 7 11 13 | 2-2-2-4-2-4 |
| 62 |  | 16 | `■·■·│■···│■·■·│■···` | 1 3 5 9 11 13 | 2-2-4-2-2-4 |
| 63 |  | 16 | `■·■·│■·■·│■··■│····` | 1 3 5 7 9 12 | 2-2-2-2-3-5 |
| 64 |  | 16 | `■·■·│■·■·│·■·■│····` | 1 3 5 7 10 12 | 2-2-2-3-2-5 |
| 65 |  | 16 | `■·■·│■··■│·■·■│····` | 1 3 5 8 10 12 | 2-2-3-2-2-5 |
| 66 |  | 16 | `■·■·│·■·■│·■·■│····` | 1 3 6 8 10 12 | 2-3-2-2-2-5 |
| 67 |  | 16 | `■··■│·■·■│·■·■│····` | 1 4 6 8 10 12 | 3-2-2-2-2-5 |
| 68 |  | 16 | `■·■·│■·■·│■·■·│····` | 1 3 5 7 9 11 | 2-2-2-2-2-6 |
| 69 |  | 16 | `■·■·│■·■·│■·■·│·■··` | 1 3 5 7 9 11 14 | 2-2-2-2-2-3-3 |
| 70 |  | 16 | `■·■·│■·■·│■··■│·■··` | 1 3 5 7 9 12 14 | 2-2-2-2-3-2-3 |
| 71 | `SAMBA` | 16 | `■·■·│■·■·│·■·■│·■··` | 1 3 5 7 10 12 14 | 2-2-2-3-2-2-3 |
| 72 |  | 16 | `■·■·│■·■·│■·■·│■···` | 1 3 5 7 9 11 13 | 2-2-2-2-2-2-4 |
<!-- END GENERATED -->

## `MOTHER`

<!-- BEGIN GENERATED mother -->
| `PRIME` | Name | Steps | Pattern | Hits on | Intervals |
|---:|---|---:|---|---|---|
| 1 | `FOUR ON FLOOR` | 16 | `■···│■···│■···│■···` | 1 5 9 13 | 4-4-4-4 |
| 2 | `BACKBEAT` | 16 | `····│■···│····│■···` | 5 13 | 8-8 |
| 3 | `OFF-BEATS` | 16 | `··■·│··■·│··■·│··■·` | 3 7 11 15 | 4-4-4-4 |
| 4 | `ROCK KICK` | 16 | `■···│····│■·■·│····` | 1 9 11 | 8-2-6 |
| 5 | `SHIKO` | 16 | `■···│■·■·│··■·│■···` | 1 5 7 11 13 | 4-2-4-2-4 |
| 6 | `SON CLAVE` | 16 | `■··■│··■·│··■·│■···` | 1 4 7 11 13 | 3-3-4-2-4 |
| 7 | `SOUKOUS` | 16 | `■··■│··■·│··■■│····` | 1 4 7 11 12 | 3-3-4-1-5 |
| 8 | `RUMBA CLAVE` | 16 | `■··■│···■│··■·│■···` | 1 4 8 11 13 | 3-4-3-2-4 |
| 9 | `BOSSA NOVA` | 16 | `■··■│··■·│··■·│·■··` | 1 4 7 11 14 | 3-3-4-3-3 |
| 10 | `GAHU` | 16 | `■··■│··■·│··■·│··■·` | 1 4 7 11 15 | 3-3-4-4-2 |
| 11 | `FUME-FUME` | 12 | `■·■│·■·│·■·│■··` | 1 3 5 8 10 | 2-2-3-2-3 |
| 12 | `BEMBE` | 12 | `■·■│·■■│·■·│■·■` | 1 3 5 6 8 10 12 | 2-2-1-2-2-2-1 |
| 13 | `TRESILLO` | 8 | `■··■│··■·` | 1 4 7 | 3-3-2 |
| 14 | `HABANERA` | 8 | `■··■│■·■·` | 1 4 5 7 | 3-1-2-2 |
| 15 | `CINQUILLO` | 8 | `■·■■│·■■·` | 1 3 4 6 7 | 2-1-2-1-2 |
| 16 | `CUMBIA` | 4 | `■·■■` | 1 3 4 | 2-1-1 |
| 17 | `KHAFIF-E-RAMAL` | 5 | `■·■··` | 1 3 | 2-3 |
| 18 | `YORK-SAMAI` | 6 | `■■■■■·` | 1 2 3 4 5 | 1-1-1-1-2 |
| 19 | `RUCHENITZA` | 7 | `■·■·■··` | 1 3 5 | 2-2-3 |
| 20 | `BULGARIAN` | 7 | `■·■·■·■` | 1 3 5 7 | 2-2-2-1 |
| 21 | `NAWAKHAT` | 7 | `■·■■·■■` | 1 3 4 6 7 | 2-1-2-1-1 |
| 22 | `TUAREG BENDIR` | 8 | `■·■■│■■■■` | 1 3 4 5 6 7 8 | 2-1-1-1-1-1-1 |
| 23 | `AKSAK` | 9 | `■·■·■·■··` | 1 3 5 7 | 2-2-2-3 |
| 24 | `AGSAG-SAMAI` | 9 | `■·■·■·■·■` | 1 3 5 7 9 | 2-2-2-2-1 |
| 25 | `ZAPPA` | 11 | `■··■··■··■·` | 1 4 7 10 | 3-3-3-2 |
| 26 | `MUSSORGSKY` | 11 | `■·■·■·■·■··` | 1 3 5 7 9 | 2-2-2-2-3 |
| 27 | `VENDA CLAP` | 12 | `■··│■·■│··■│·■·` | 1 4 6 9 11 | 3-2-3-2-2 |
| 28 | `MPRE` | 12 | `■·■│■·■│·■■│·■·` | 1 3 4 6 8 9 11 | 2-1-2-2-1-2-2 |
| 29 | `SAMBA` | 16 | `■·■·│·■·■│·■··│■·■·` | 1 3 6 8 10 13 15 | 2-3-2-2-3-2-2 |
| 30 | `NGBAKA-MAIBO` | 16 | `■·■·│■·■■│·■·■│·■■·` | 1 3 5 7 8 10 12 14 15 | 2-2-2-1-2-2-2-1-2 |
<!-- END GENERATED -->

## `EUCLID`

<!-- BEGIN GENERATED euclid -->
| `PRIME` | Name | Steps | Pattern | Hits on | Intervals |
|---:|---|---:|---|---|---|
| 1 |  | 16 | `■···│····│····│····` | 1 | 16 |
| 2 |  | 16 | `■···│····│■···│····` | 1 9 | 8-8 |
| 3 |  | 16 | `■···│··■·│···■│····` | 1 7 12 | 6-5-5 |
| 4 | `FOUR ON FLOOR` | 16 | `■···│■···│■···│■···` | 1 5 9 13 | 4-4-4-4 |
| 5 | `BOSSA NOVA` | 16 | `■···│■··■│··■·│·■··` | 1 5 8 11 14 | 4-3-3-3-3 |
| 6 |  | 16 | `■··■│··■·│■··■│··■·` | 1 4 7 9 12 15 | 3-3-2-3-3-2 |
| 7 | `SAMBA` | 16 | `■··■│·■·■│··■·│■·■·` | 1 4 6 8 11 13 15 | 3-2-2-3-2-2-2 |
| 8 |  | 16 | `■·■·│■·■·│■·■·│■·■·` | 1 3 5 7 9 11 13 15 | 2-2-2-2-2-2-2-2 |
| 9 | `NGBAKA-MAIBO` | 16 | `■·■·│■·■·│■■·■│·■·■` | 1 3 5 7 9 10 12 14 16 | 2-2-2-2-1-2-2-2-1 |
| 10 |  | 16 | `■·■·│■■·■│■·■·│■■·■` | 1 3 5 6 8 9 11 13 14 16 | 2-2-1-2-1-2-2-1-2-1 |
| 11 |  | 16 | `■·■■│·■■·│■■·■│■·■■` | 1 3 4 6 7 9 10 12 13 15 16 | 2-1-2-1-2-1-2-1-2-1-1 |
| 12 |  | 16 | `■·■■│■·■■│■·■■│■·■■` | 1 3 4 5 7 8 9 11 12 13 15 16 | 2-1-1-2-1-1-2-1-1-2-1-1 |
| 13 |  | 16 | `■·■■│■■·■│■■■·│■■■■` | 1 3 4 5 6 8 9 10 11 13 14 15 16 | 2-1-1-1-2-1-1-1-2-1-1-1-1 |
| 14 |  | 16 | `■·■■│■■■■│■·■■│■■■■` | 1 3 4 5 6 7 8 9 11 12 13 14 15 16 | 2-1-1-1-1-1-1-2-1-1-1-1-1-1 |
| 15 |  | 16 | `■·■■│■■■■│■■■■│■■■■` | 1 3 4 5 6 7 8 9 10 11 12 13 14 15 16 | 2-1-1-1-1-1-1-1-1-1-1-1-1-1-1 |
| 16 |  | 12 | `■··│···│···│···` | 1 | 12 |
| 17 |  | 12 | `■··│···│■··│···` | 1 7 | 6-6 |
| 18 |  | 12 | `■··│·■·│··■│···` | 1 5 9 | 4-4-4 |
| 19 | `FANDANGO` | 12 | `■··│■··│■··│■··` | 1 4 7 10 | 3-3-3-3 |
| 20 | `VENDA CLAP` | 12 | `■··│■·■│··■│·■·` | 1 4 6 9 11 | 3-2-3-2-2 |
| 21 |  | 12 | `■·■│·■·│■·■│·■·` | 1 3 5 7 9 11 | 2-2-2-2-2-2 |
| 22 | `MPRE` | 12 | `■·■│·■·│■■·│■·■` | 1 3 5 7 8 10 12 | 2-2-2-1-2-2-1 |
| 23 |  | 12 | `■·■│■·■│■·■│■·■` | 1 3 4 6 7 9 10 12 | 2-1-2-1-2-1-2-1 |
| 24 |  | 12 | `■·■│■■·│■■■│·■■` | 1 3 4 5 7 8 9 11 12 | 2-1-1-2-1-1-2-1-1 |
| 25 |  | 12 | `■·■│■■■│■·■│■■■` | 1 3 4 5 6 7 9 10 11 12 | 2-1-1-1-1-2-1-1-1-1 |
| 26 |  | 12 | `■·■│■■■│■■■│■■■` | 1 3 4 5 6 7 8 9 10 11 12 | 2-1-1-1-1-1-1-1-1-1-1 |
| 27 |  | 8 | `■···│····` | 1 | 8 |
| 28 |  | 8 | `■···│■···` | 1 5 | 4-4 |
| 29 | `TRESILLO` | 8 | `■··■│··■·` | 1 4 7 | 3-3-2 |
| 30 |  | 8 | `■·■·│■·■·` | 1 3 5 7 | 2-2-2-2 |
| 31 | `CINQUILLO` | 8 | `■·■·│■■·■` | 1 3 5 6 8 | 2-2-1-2-1 |
| 32 |  | 8 | `■·■■│■·■■` | 1 3 4 5 7 8 | 2-1-1-2-1-1 |
| 33 | `TUAREG BENDIR` | 8 | `■·■■│■■■■` | 1 3 4 5 6 7 8 | 2-1-1-1-1-1-1 |
<!-- END GENERATED -->
