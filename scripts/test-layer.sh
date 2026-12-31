#!/usr/bin/env bash
# Host integration tests for the Phase 10 editable layer shell features.
#
# Builds the host x5sh and checks: layer rc loading (env + aliases), runtime
# alias builtin, layer bin scripts/tool overrides, path confinement, and live
# rc auto-reload in an interactive shell.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/env.sh"

TMP="${TMPDIR:-/tmp}/x5-layer-test-$$"
mkdir -p "$TMP"
trap 'rm -rf "$TMP"' EXIT
TARGET="$TMP/target"
LAYER="$TMP/layer"
mkdir -p "$LAYER/shell" "$LAYER/bin"

cat > "$LAYER/shell/rc.sh" <<'EOF'
export LAYER_TEST_OK=yes
alias ll='echo LL'
alias greet='echo hi'
alias hello-layer='echo hello1'
EOF
cat > "$LAYER/bin/x5-example" <<'EOF'
#!/bin/sh
echo "example:$1"
EOF
cat > "$LAYER/bin/git" <<'EOF'
#!/bin/sh
echo "fake git:$*"
EOF
chmod +x "$LAYER/bin/x5-example" "$LAYER/bin/git"

# Default layer JSON files in Layer.kt must remain valid JSON.
python3 - "$X5_ROOT/app/src/main/java/dev/x5/app/Layer.kt" <<'PY'
import json, re, sys
src = open(sys.argv[1]).read()
for name in ("DEFAULT_THEME", "DEFAULT_TERMINAL", "DEFAULT_BROWSER", "DEFAULT_FILES",
             "PRESET_SINGLE", "PRESET_DEV"):
    m = re.search(r"private val " + name + r' = """\n(.*?)"""\.trimStart\(\)', src, re.S)
    if not m:
        raise SystemExit(f"missing default {name}")
    json.loads(m.group(1))
print("ok: default layer JSON templates")
PY

(cd "$X5_ROOT/rust" && CARGO_TARGET_DIR="$TARGET" cargo build -q --bin x5sh)
SH="$TARGET/debug/x5sh"

fail() { echo "FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }

OUT=$(X5_LAYER_DIR="$LAYER" PATH="$LAYER/bin:/usr/bin:/bin" \
    "$SH" --shell -c 'echo val=$LAYER_TEST_OK; ll; greet there; x5-example arg; git status' 2>&1)
grep -qx 'val=yes' <<<"$OUT" || fail "layer rc env: $OUT"
grep -qx 'LL' <<<"$OUT" || fail "alias ll: $OUT"
grep -qx 'hi there' <<<"$OUT" || fail "alias with args: $OUT"
grep -qx 'example:arg' <<<"$OUT" || fail "layer bin script: $OUT"
grep -qx 'fake git:status' <<<"$OUT" || fail "layer bin tool override: $OUT"
ok "layer rc env, aliases, bin scripts and tool override"

OUT=$(X5_LAYER_DIR="$LAYER" "$SH" --shell -c "alias foo='echo bar'; foo" 2>&1)
grep -qx 'bar' <<<"$OUT" || fail "runtime alias builtin: $OUT"
ok "runtime alias builtin"

OUT=$(X5_LAYER_DIR="$LAYER" "$SH" --shell -c 'layer edit theme.json; layer edit ../escape' 2>&1 || true)
grep -qx "$LAYER/theme.json" <<<"$OUT" || fail "layer edit path: $OUT"
grep -q 'base is locked' <<<"$OUT" || fail "layer path confinement: $OUT"
ok "layer edit path + base-lock guard"

python3 - "$SH" "$LAYER" <<'PY'
import os, pty, select, subprocess, sys, time

sh, layer = sys.argv[1], sys.argv[2]
env = dict(os.environ)
env["X5_LAYER_DIR"] = layer
env["PATH"] = layer + "/bin:/usr/bin:/bin"
master, slave = pty.openpty()
p = subprocess.Popen([sh, "--shell"], stdin=slave, stdout=slave, stderr=slave,
                     env=env, close_fds=True)
os.close(slave)
buf = b""

def read_until(needle, timeout=5.0):
    global buf
    end = time.time() + timeout
    while needle not in buf:
        if time.time() > end:
            raise SystemExit(f"timeout waiting for {needle!r}, got {buf!r}")
        r, _, _ = select.select([master], [], [], 0.1)
        if r:
            try:
                buf += os.read(master, 4096)
            except OSError:
                break

def send(s):
    os.write(master, s)

try:
    read_until(b"$ ")
    send(b"hello-layer\r")
    read_until(b"hello1")
    read_until(b"$ ")
    rc = os.path.join(layer, "shell", "rc.sh")
    with open(rc) as f:
        text = f.read().replace("hello1", "hello2")
    with open(rc, "w") as f:
        f.write(text + "\n# touch\n")
    buf = b""
    send(b"\r")  # empty command; loop checks rc before next prompt
    read_until(b"layer rc reloaded")
    read_until(b"$ ")
    buf = b""
    send(b"hello-layer\r")
    read_until(b"hello2")
finally:
    try:
        os.write(master, b"\x04")
    except OSError:
        pass
    try:
        p.wait(timeout=2)
    except Exception:
        p.kill()
    os.close(master)
PY
ok "interactive live rc auto-reload"

echo "PASS: layer host tests"
