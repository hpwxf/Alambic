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
| progress file | fichier d'avancement | `docs/plan/avancement/etape-N.md` |
| reference screen | écran de référence | a `.screen` snapshot of a simulator scenario (never "golden") |

## Module and panel

| English | French | Meaning |
|---|---|---|
| jack | prise | a physical input or output socket (`CV1`, `TR1`, A–D) |
| panel | panneau | the buttons and encoders, and what they edit |
| press, long press, click | appui, appui long, clic | an encoder's push; "click" for a short one |
| button chord | accord (de boutons) | `up` + `down` held together |
| power-up | démarrage | the module starting |
| calibration wizard | assistant de calibration | `CalibrationWizard`, the step-by-step calibration |
| coarse step, fine step | pas grossier, pas fin | the wizard's increments on a DAC point |
| loopback | rebouclage | an output patched into an input to measure it |
| system screen | écran système | `SETUP` |
| global settings page | page des réglages globaux | the page opened by a long press on `down` |
| abort | abandonner | leave without applying |

## Applets and routing

| English | French | Meaning |
|---|---|---|
| applet, app | applet, app | a behaviour picked from the menu (`AppId`) |
| instance, slot | instance, emplacement | one of the four places an applet runs in |
| focus | focus | the instance the panel edits |
| port | port | an input or output an applet declares |
| lane | voie | one of a route's four channels, one per jack |
| routing page | page de routage | where ports are sent to jacks |
| setting | réglage | a parameter shown on an applet's page |
| assignment | assignation | a CV input attached to a setting |
| freeze | freeze, gel | editing a copy of the focused app while it plays (D-049) |
| patch | patch | the whole module state saved by name |
| arena | arena | the shared buffer lent to one instance (D-062) |
| lease | bail | the arena held by one instance |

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

A word that two rows share ("step") is told apart by its context: a plan has steps and lots, a sequence has steps
and places.
