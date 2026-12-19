#!/usr/bin/env bash
# Profiles ACIDITY on a running module through the probe: one
# `cargo probe stats --fresh`, the loop's and the audio interrupt's main
# stages kept (docs/agents/firmware.md, "Measuring costs"; journal/D-051).
#
# Usage: scripts/profile-acidity.sh [seconds per case] [label]
#   INSTANCES=4 scripts/profile-acidity.sh   # several at once (journal/D-046)
#   RESO=100 DRIVE=0 scripts/profile-acidity.sh
#   LEGATO=off SLIDE_MS=200 scripts/profile-acidity.sh   # a gate on TR1: no slide, or long ones
#
# The voice computes its whole path, gate or not: the oscillator, the
# envelopes and the ladder every sample; DRIVE above 0 adds its tanh, a
# slide under way (a gate held with LEGATO ON, or TR3 high) its exp2 and
# its inverse. Patch a gate into TR1 to time those too: while it is held,
# LEGATO ON slides to each pitch the noise of CV1, which the script adds to
# NOTE, gives it; compare with LEGATO=off, the same gate without a slide.
# With INSTANCES above two, each plays OUT alone, on A, B, C and D in turn;
# with two, the first takes A and B, the second C and D.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
seconds=${1:-10}
label=${2:-}
instances=${INSTANCES:-1}
if [ "$instances" -lt 1 ] || [ "$instances" -gt 4 ]; then
  echo "INSTANCES must be 1 to 4 (MAX_INSTANCES)" >&2
  exit 1
fi
probe() { cargo -q probe "$@" 2>/dev/null; }
# Rows sit two spaces under their section's title (`cargo probe stats`); a
# title is printed only when one of its rows is kept.
keep='tick|update|outputs|render|publish|audio|audio_period|voice|voice_params|frame'
filter() {
  awk -v keep="^  ($keep) " '
    /^\/dev|^us / { print; next }
    /^[^ ]/ { title = $0; next }
    $0 ~ keep { if (title != "") { print title; title = "" } print }
  '
}

# One instance left, in slot 1, a fresh ACIDITY (slots count from 1).
for slot in 4 3 2; do probe remove "@$slot" >/dev/null || true; done
probe focus @1 >/dev/null || true
probe select acidity >/dev/null
if [ "$instances" -gt 2 ]; then probe route @1 env=off >/dev/null; fi
for slot in $(seq 2 "$instances"); do
  probe add acidity >/dev/null
  if [ "$instances" -gt 2 ]; then probe route "@$slot" env=off >/dev/null; fi
done
for slot in $(seq 1 "$instances"); do
  probe set "@$slot" reso "${RESO:-90}" >/dev/null
  probe set "@$slot" drive "${DRIVE:-50}" >/dev/null
  probe set "@$slot" shape 50 >/dev/null
  probe set "@$slot" slide "${SLIDE_MS:-60}" >/dev/null
  probe set "@$slot" legato "${LEGATO:-on}" >/dev/null
  probe assign "@$slot" note input=cv1 effect=add >/dev/null
done
probe focus @1 >/dev/null

# Long enough for what the sets put on the screen to go: a profile taken
# with it there draws another frame.
sleep 5
echo "=== ${label:+$label, }${instances} x ACIDITY, RESO ${RESO:-90} %, DRIVE ${DRIVE:-50} %, LEGATO ${LEGATO:-on}, SLIDE ${SLIDE_MS:-60} ms ($seconds s)"
probe stats --fresh "$seconds" | filter
