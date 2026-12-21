# Glossary — `Alambic`

The terms the journal (`journal/`) and the applets' user guides (`crates/oc-core/src/apps/<name>/README.md`) use,
with the French word older journal entries use, so that a translation always gives the same English. A new term goes
here when an entry or a guide first needs it (journal/D-063).

## Journal and plan

| English | French | Meaning |
|---|---|---|
| step (of the plan) | étape | a stage of `PLAN.md`, `docs/plan/etape-N-*.md` |
| lot | lot | a unit of work within a plan step (`4a`, `7c`) |
| revision | révision | a dated change to an entry, `Rn` |
| open point | point ouvert | a doubt found on review, not settled |
| acceptance test | test d'acceptation | a test that checks one criterion of a lot, written before the code |
| review | relecture, revue | a reading of a lot's diff by someone with no part in it, before it closes (`docs/agents/review.md`) |
| reserve | réserve | a review finding or a check neither done nor dismissed: recorded, with its reason, until a later lot treats it |
| parallel line | ligne parallèle | a branch from `master`, worked wherever, landing on `master` by rebase |
| provisional identifier | identifiant provisoire | a journal entry's or revision's name on a line (`D-new-<slug>`, `R-new-<word>`), numbered when the line lands |
| progress file | fichier d'avancement | `docs/plan/avancement/etape-N.md` |
| reference screen | écran de référence | a `.screen` snapshot of a simulator scenario (never "golden") |
| consolidation | consolidation | rewriting an entry's text in force at its migration; its drift revisions say "recorded on consolidation" |

## Module and panel

| English | French | Meaning |
|---|---|---|
| jack | prise | a physical input or output socket (`CV1`, `TR1`, A–D) |
| panel | panneau | the buttons and encoders, and what they edit |
| press, long press, click | appui, appui long, clic | an encoder's push; "click" for a short one |
| button chord | accord (de boutons) | `up` + `down` held together (the menu chord), or both encoder switches (the encoders' chord) |
| power-up | démarrage | the module starting |
| calibration wizard | assistant de calibration | `CalibrationWizard`, the step-by-step calibration |
| coarse step, fine step | pas grossier, pas fin | the wizard's increments on a DAC point |
| loopback | rebouclage | an output patched into an input to measure it |
| system screen | écran système | `SETUP` |
| global settings page | page des réglages globaux | the page opened by a long press on `down` |
| abort | abandonner | leave without applying |
| boot screen | écran de démarrage | the 1.5 s screen shown at power-up (D-020) |
| build identifier | identifiant de build | short hash plus `-dirty` (D-025) |
| safe mode | mode secours | the system screen opened by `up` + `down` held at power-up (D-026) |
| overlay | surimpression | a screen drawn while the applets keep running (the menu, the routing page) |
| scroll bar | ascenseur | the dotted track and thumb beside a list of settings |
| probe | sonde | the module's binary USB CDC port and the host tool `cargo probe` (D-029) |
| emulated EEPROM | EEPROM émulée | Teensyduino's sectors at `0x601F_0000`, here the settings and the patches |
| restore program | programme de restauration | the last flash sector, never written |
| frame | trame | one whole screen image (1 024 bytes) |
| page (of the screen) | page | an eighth of a frame, a band 8 pixels high, the unit the OLED controller receives |
| chunk | tronçon | a piece of a frame sent between two DAC bursts (D-033) |
| DAC burst | rafale (du DAC) | the four DAC words the DMA writes each audio period; not `RATCHET`'s burst |
| ring slot | emplacement (de l'anneau) | one entry of the DAC's DMA ring (D-042); not an instance slot |
| real-time path | chemin temps réel | the audio interrupt, the DMA and the screen chunks (`oc-realtime`) |
| pre-flash gate | barrière d'avant flash | the checks of `oc-image` run before any flash (D-016, D-031) |
| scenario | scénario | a `.scn` text file of timed inputs replayed by the simulator |
| level (of `TESTING.md`) | niveau | a test level; level 9 is the manual hardware checklist |

## Applets and routing

| English | French | Meaning |
|---|---|---|
| applet, app | applet, app | a behaviour picked from the menu (`AppId`) |
| instance, slot | instance, emplacement | one of the four places an applet runs in |
| focus | focus | the instance the panel edits |
| port | port | an input or output an applet declares |
| lane | voie | one of the four channels of what an instance plays, one per jack; its ports are its lanes up to four, and may be twelve (D-046) |
| routing page | page de routage | where ports are sent to jacks |
| setting | réglage | a parameter shown on an applet's page |
| assignment | assignation | an input (a jack, an instance's port) attached to a setting, shaped, and what it does to its value (D-035, D-048) |
| patch | patch | the whole module state saved by name |
| arena | arena | the shared buffer lent to one instance (D-062) |
| lease | bail | the arena held by one instance |
| input map | carte d'entrées | an instance's input ports sent to jacks, internal ports or `OFF` (`InputRoute`, D-046) |
| normalisation | normalisation | what a trigger port reads when routed to `OFF` (`Rest`, D-046) |
| internal routing | routage interne | an applet's CV port read by an instance, itself included, without a cable (D-048) |
| shared source | source partagée | what belongs to the module and any input can read: `CLK`, `RST`, the cells (D-074) |
| cell | case | one of `G1` to `G12`: a number, a level or a function set once, free while its kind is `OFF` (D-074) |
| shared number | nombre partagé | what a cell `NUM` gives: a number in the unit of the setting that reads it, not a voltage (D-074) |
| `CLK`, ratio | `CLK`, rapport | the module's clock, and how many pulses a beat (`x4`) or beats a pulse (`/4`) an input reads of it (D-074) |
| beat | temps | a quarter note of `CLK` |
| link (between slots) | lien | one slot reading another's port, by an input port or an assignment (D-048) |
| unplug (a link) | débrancher | set an input port reading the link to `OFF`, or an assignment's input to none (D-048) |
| page `REPLACE` | page `REPLACE` | the page that lists a slot's links before the menu replaces its applet: `KEEP`, `UNPLUG`, `CANCEL` (D-048) |
| range seen | plage vue | the lowest and highest level of an assigned input over the four seconds its page draws, before and after its operations (D-035) |
| shaped signal | signal mis en forme | an input once through its operations (D-035) |
| mode (of an input) | mode (d'une entrée) | what an input does to the panel's value: `SET`, `ADD`, `MULT` (D-035) |
| operation (on an input) | opération (sur une entrée) | one of the four steps, `ADD`, `MULT`, `MIN`, `MAX`, an input goes through before its mode (D-035) |
| setup | `Setup` | what a generator's parameters decide, prepared outside the audio context (D-040) |
| bank | banc | the supersaw's seven oscillators, rendered once per sample (D-037) |
| part | part | what one output takes from a bank (`Mono`, `Left`, `Right`, `Sub`) |
| take | enregistrement | what `RECORDER` holds in the arena (D-062) |
| voice (of a take) | voie | one recorded channel of `RECORDER`, `CV` or `GATE`; not a routing lane, nor the playback `Voice` |
| voice (of `WEAVE`) | voix | one of `WEAVE`'s four rhythms: the first drawn and edited, the three others derived from it by `MODIFY` and a factor; not the playback `Voice` |
| range (of a take) | plage (utile) | the part of a take that plays, edited with the left encoder |
| overview | aperçu | the min / max shape of a take, kept at the end of the arena |
| timeline | frise | `RATCHET`'s drawing of the burst at the bottom of its screen |
| pattern (of `CATALYST`) | motif | a loop of 4 to 16 steps, some hit, which `PRIME` picks (D-068) |
| bank (of patterns) | banque | the set of patterns `PRIME` picks from, `NUMERIC`, `MOTHER` or `EUCLID`; not the supersaw's bank |
| lane (of `CATALYST`) | voie | one of `CATALYST`'s four rhythms, derived from `PRIME` by its `FACTOR`; not a routing lane |
| playhead | tête de lecture | the mark that follows the time elapsed in a burst or a sequence |

## Signals and sequences

| English | French | Meaning |
|---|---|---|
| level | niveau | a held output value, in millivolts |
| edge | front | a trigger's rise |
| gate | gate | a high level held for a duration |
| burst | rafale | `RATCHET`'s repeated triggers |
| step (of a sequence) | pas | one position of a looping sequence |
| draw, redraw | tirage, retirer | a random choice, made once and kept |
| place | place | a step's position in `MELODY`'s window, `u` from 0 to 1 |
| window | fenêtre | the pitch range the places map to |
| pitch | hauteur | a note's height, in semitones or cents |
| root, scale, degree | tonique, gamme, degré | |
| rest, tie | silence, liaison | a step that does not play; a step played without a new gate |
| held | tenu | kept until the next change |
| armed reset | reset armé | the next clock plays the first step |
| close (chord) | (accord) serré | not inverted |
| debounce | anti-rebond | a level accepted after N identical samples (D-019) |
| edge capture | capture des fronts | the GPIO edge latch, read and cleared once per tick (D-019, D-023) |
| activity | activité | an input's peak-to-peak excursion over a window (D-019, D-024) |
| presence | présence | whether an input carries something, derived from its signal (D-024) |
| hold | maintien | how long the evidence keeps an input present (D-024) |
| strike | frappe | what starts a sound afresh: `ACIDITY`'s note start (`STRIKE`), as opposed to its gate (D-051); `MORTAR`'s hit, on `TRIG`'s rising edge |
| hit | coup | a step of a pattern that plays (`CATALYST`) |
| accent | accent | a hit marked louder: `WEAVE`'s accented step on `ACC1` to `ACC4`, `ACIDITY`'s `ACC`, `CATALYST`'s hit that meets its neighbour lane's |

A word that two rows share ("step") is told apart by its context: a plan has steps and lots, a sequence has steps
and places.
