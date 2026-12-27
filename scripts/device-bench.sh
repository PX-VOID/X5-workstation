#!/system/bin/sh
# On-device runtime benchmark.
# Run from adb shell:
#   sh /data/local/tmp/x5rt-arm64/bench.sh arm64
#   sh /data/local/tmp/x5rt-x86_64/bench.sh x86_64
MODE="${1:-arm64}"
D="/data/local/tmp/x5rt-$MODE"
A="$D/busybox"
C="$D/x5-proto"
B="$D/proot"
BR="$D/rootfs"
export PROOT_TMP_DIR="$D/ptmp"
mkdir -p "$PROOT_TMP_DIR"
GUEST_ENV="/usr/bin/env -i HOME=/root PATH=/usr/bin:/bin:/usr/sbin:/sbin"

timeit() {
    name="$1"
    shift
    "$@" >/dev/null 2>&1
    n=40
    t0=$(date +%s%N)
    i=0
    while [ $i -lt $n ]; do
        "$@" >/dev/null 2>&1
        i=$((i + 1))
    done
    t1=$(date +%s%N)
    us=$(( (t1 - t0) / n / 1000 ))
    echo "$name: $us us per run (N=$n)"
}

tree_rss() {
    root="$1"
    pids=$(ps -A -o PID,PPID | awk -v root="$root" '
        NR > 1 { parent[$1] = $2 }
        END {
            for (p in parent) {
                x = p
                while (x in parent) {
                    if (x == root) { printf "%s ", p; break }
                    if (parent[x] == 0 || parent[x] == x) break
                    x = parent[x]
                }
            }
        }')
    total=0
    count=0
    for q in $pids; do
        r=$(awk '/^Rss:/{print $2}' /proc/$q/smaps_rollup 2>/dev/null)
        total=$((total + r))
        count=$((count + 1))
    done
    echo "${total} kB RSS across ${count} process(es)"
}

# Idle shell that waits on a pipe (last process of the pipeline is the root).
memit() {
    name="$1"
    shift
    sleep 30 | "$@" >/dev/null 2>&1 &
    root=$!
    sleep 1
    echo "$name: $(tree_rss "$root")"
    kill "$root" 2>/dev/null
    wait "$root" 2>/dev/null
}

# Idle process with its own sleep mode (x5-proto --sleep).
memdirect() {
    name="$1"
    shift
    "$@" >/dev/null 2>&1 &
    root=$!
    sleep 1
    echo "$name: $(tree_rss "$root")"
    kill "$root" 2>/dev/null
    wait "$root" 2>/dev/null
}

echo "== mode=$MODE =="
ls -l "$A" "$B" "$C" 2>&1
timeit "A bundled static busybox (echo)" "$A" echo hello
# shellcheck disable=SC2086
timeit "B proot + Alpine sh (echo)" "$B" -r "$BR" -w / $GUEST_ENV /bin/sh -c "echo hello"
timeit "C native bionic x5-proto (version)" "$C" version
memit "A idle (busybox sh)" "$A" sh
# shellcheck disable=SC2086
memit "B idle (proot + Alpine sh)" "$B" -r "$BR" -w / $GUEST_ENV /bin/sh
memdirect "C idle (x5-proto --sleep 5)" "$C" --sleep 5
