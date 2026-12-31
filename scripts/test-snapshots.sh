#!/usr/bin/env bash
# Host integration tests for the Phase 11 snapshot/self-heal store primitives.
#
# Exercises the shared x5backup delta store used by X5 self-heal:
# add layer path, pre-change snapshot, changed file snapshot (delta size),
# restore, prune keep, and state dir left untouched.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/env.sh"

TMP="${TMPDIR:-/tmp}/x5-snap-test-$$"
mkdir -p "$TMP"
trap 'rm -rf "$TMP"' EXIT
TARGET="$TMP/target"
STORE="$TMP/store"
LAYER="$TMP/layer"
mkdir -p "$LAYER/shell" "$TMP/home/x5-state"
printf 'bg=#0B0F14\n' > "$LAYER/theme.json"
printf 'alias ll="ls -l"\n' > "$LAYER/shell/rc.sh"
printf 'keep-state\n' > "$TMP/home/x5-state/layout.json"

(cd "$X5_ROOT/rust" && CARGO_TARGET_DIR="$TARGET" cargo build -q --bin x5backup)
BK="$TARGET/debug/x5backup"
fail() { echo "FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }

# Run without X5_HOME/control env, like Snapshots.kt does for self-heal.
run_bk() {
    env -i PATH="/usr/bin:/bin" "$BK" --store "$STORE" "$@"
}

run_bk add "$LAYER" >/dev/null
run_bk snapshot before >/dev/null
S1=$(ls "$STORE/snapshots"/*.manifest | wc -l)
[ "$S1" = 1 ] || fail "expected 1 snapshot"
[ -f "$TMP/home/x5-state/layout.json" ] || fail "self-heal snapshot deleted app task state"
ok "no-state snapshot + add selected layer"

printf 'bg=#102030\n' > "$LAYER/theme.json"
run_bk snapshot changed >/dev/null
S2=$(ls "$STORE/snapshots"/*.manifest | wc -l)
[ "$S2" = 2 ] || fail "expected 2 snapshots"
# Break the layer, then restore latest and check content + delta storage.
printf 'broken {{{\n' > "$LAYER/theme.json"
rm -f "$LAYER/shell/rc.sh"
OUT=$(run_bk restore latest --no-state)
grep -q '^ok: restored snapshot' <<<"$OUT" || fail "restore: $OUT"
grep -qx 'bg=#102030' "$LAYER/theme.json" || fail "restore did not restore theme"
[ -f "$LAYER/shell/rc.sh" ] || fail "restore did not restore removed rc"
ok "restore recovers changed and missing layer files"

# Check delta: a second snapshot with one small change must add far less than
# the logical layer size. Store only new chunks, manifests are small.
BIG="$LAYER/big.dat"
python3 - "$BIG" <<'PY'
import sys
open(sys.argv[1], "wb").write((b"x5-selfheal-delta-line\n" * 4000))
PY
run_bk snapshot big1 >/dev/null
run_bk snapshot big2 >/dev/null
STORED=$(find "$STORE/objects" -type f -printf '%s\n' | awk '{s+=$1} END{print s+0}')
[ "$STORED" -lt 100000 ] || fail "delta store too big: $STORED"
ok "delta storage stays small ($STORED bytes objects)"

# Prune keeps newest N and deletes unreferenced chunks.
run_bk prune --keep 2 >/dev/null
COUNT=$(ls "$STORE/snapshots"/*.manifest | wc -l)
[ "$COUNT" = 2 ] || fail "prune keep 2 left $COUNT snapshots"
LATEST=$(cat "$STORE/refs/latest")
[ -f "$STORE/snapshots/$LATEST.manifest" ] || fail "latest ref points to pruned snapshot"
run_bk prune --keep 2 --dry-run >/dev/null
ok "prune --keep + dry-run"

echo "PASS: snapshot host tests"
