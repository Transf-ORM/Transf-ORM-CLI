#!/usr/bin/env bash
# Benchmark `transf-orm convert` on synthetic Prisma schemas of increasing size.
#
# Runs inside the reference environment (benches/compose.yaml): start it with
# `bash benches/bench.sh`, not directly. Protocol: see benches/README.md.
# Output: benches/results/<YYYY-MM-DD>-<commit>-env<version>/
#
# Usage:  bash benches/bench.sh [sizes...]      (default: 10 50 100 200 500 1000)
# Env:    RUNS (default 30), WARMUP (default 3), RSS_RUNS (default 5),
#         INSTR_RUNS (default 3)

set -euo pipefail

cd "$(dirname "$0")/.."

if [ -z "${TRANSF_ORM_BENCH_ENV:-}" ]; then
    echo "error: run the benchmark through the reference environment: bash benches/bench.sh" >&2
    exit 1
fi

SIZES=("$@")
[ ${#SIZES[@]} -eq 0 ] && SIZES=(10 50 100 200 500 1000)
RUNS=${RUNS:-30}
WARMUP=${WARMUP:-3}
RSS_RUNS=${RSS_RUNS:-5}
INSTR_RUNS=${INSTR_RUNS:-3}
SCHEMA_DIR=${SCHEMA_DIR:-benches/schemas}
BIN=${CARGO_TARGET_DIR:-target}/release/transf-orm
GNU_TIME=/usr/bin/time

commit=${BENCH_COMMIT:?set by benches/bench.sh}
dirty=""
[ "${BENCH_DIRTY:-no}" = yes ] && dirty=" (uncommitted changes)"
out="benches/results/$(date +%F)-$commit-env$TRANSF_ORM_BENCH_ENV"
mkdir -p "$out" "$SCHEMA_DIR"

# The binary is built by the compose service `prepare` (benches/bench.sh),
# with network access and all CPUs: this container only measures it.
[ -x "$BIN" ] || { echo "error: $BIN is missing, run benches/bench.sh" >&2; exit 1; }

# ── Environment ─────────────────────────────────────────────────────────────
{
    echo "# Measurement environment"
    echo
    echo "## Reference environment (identical on every machine)"
    echo
    echo "| | |"
    echo "|---|---|"
    echo "| Environment version | $TRANSF_ORM_BENCH_ENV ([benches/env/Dockerfile](../../env/Dockerfile)) |"
    echo "| Image | \`${BENCH_IMAGE:-?}\` |"
    echo "| Image id | \`${BENCH_IMAGE_ID:-?}\` |"
    echo "| Debian snapshot | $SNAPSHOT |"
    echo "| OS (image) | $(. /etc/os-release && echo "$PRETTY_NAME") |"
    echo "| rustc | $(rustc --version) |"
    echo "| valgrind | $(valgrind --version) |"
    echo "| hyperfine | $(hyperfine --version) |"
    echo "| Commit | \`$commit\`$dirty |"
    echo "| Binary | $(stat -c%s "$BIN") bytes, sha256 \`$(sha256sum "$BIN" | cut -c1-16)\` |"
    echo
    echo "## Host (affects time only)"
    echo
    echo "| | |"
    echo "|---|---|"
    echo "| Date | $(date '+%F %T %Z') |"
    echo "| CPU | $(sed -n 's/^model name[[:space:]]*:[[:space:]]*//p' /proc/cpuinfo | head -1) |"
    echo "| Logical CPUs / pinned on | $(grep -c ^processor /proc/cpuinfo) / ${BENCH_CPUSET:-not pinned} |"
    echo "| RAM | $(awk '/^MemTotal:/ {printf "%.1f GB", $2 / 1048576}' /proc/meminfo) |"
    echo "| Kernel | $(uname -r) |"
    echo "| CPU governor | $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor 2>/dev/null || echo n/a) |"
    echo "| Runs | time: $RUNS (+ $WARMUP warmup); instructions: $INSTR_RUNS; max RSS: $RSS_RUNS (max kept) |"
} > "$out/env.md"

# ── Measurements ────────────────────────────────────────────────────────────
# Instructions (valgrind cachegrind) and peak heap (valgrind DHAT) do not depend
# on the machine: they are the reference metrics. Wall time does, it is only
# indicative and compared on the same host.
instructions() {
    valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null \
        "$BIN" convert --from prisma "$1" 2>&1 >/dev/null |
        sed -n 's/.*I[[:space:]]*refs:[[:space:]]*//p' | tr -d ,
}

peak_heap() {
    valgrind --tool=dhat --dhat-out-file=/dev/null \
        "$BIN" convert --from prisma "$1" 2>&1 >/dev/null |
        sed -n 's/.*At t-gmax:[[:space:]]*\([0-9,]*\) bytes.*/\1/p' | tr -d ,
}

summary_rows=()
for n in "${SIZES[@]}"; do
    schema="$SCHEMA_DIR/models-$n.prisma"
    python3 benches/gen_schema.py "$n" > "$schema"
    schema_bytes=$(stat -c%s "$schema")

    # The run is only meaningful if the conversion succeeds.
    "$BIN" convert --from prisma "$schema" > /dev/null

    echo "==> $n models ($((schema_bytes / 1024)) KB)"

    instr=()
    for _ in $(seq "$INSTR_RUNS"); do instr+=("$(instructions "$schema")"); done
    heap=$(peak_heap "$schema")

    max_rss=0
    for _ in $(seq "$RSS_RUNS"); do
        rss=$("$GNU_TIME" -f %M "$BIN" convert --from prisma "$schema" 2>&1 >/dev/null | tail -1)
        [ "$rss" -gt "$max_rss" ] && max_rss=$rss
    done

    hyperfine --warmup "$WARMUP" --runs "$RUNS" --shell=none --output=null --style=basic \
        --export-json "$out/hyperfine-$n.json" \
        --command-name "convert $n models" \
        "$BIN convert --from prisma $schema"

    summary_rows+=("$(python3 - "$out/hyperfine-$n.json" "$n" "$schema_bytes" "$heap" "$max_rss" "${instr[@]}" <<'EOF'
import json, statistics, sys
path, n, schema_bytes, heap, rss_kb, *instr = sys.argv[1:]
instr = [int(i) for i in instr]
med = statistics.median(instr)
spread = (max(instr) - min(instr)) / med * 100
t = json.load(open(path))["results"][0]
ms = lambda s: f"{s * 1000:.2f}"
heap, schema_bytes = int(heap), int(schema_bytes)
print(
    f"| {n} | {schema_bytes / 1024:.1f} | {med / 1e6:,.1f} | {spread:.3f} % "
    f"| {heap / 1e6:.2f} | {heap / schema_bytes:.1f}× | {int(rss_kb) / 1024:.1f} "
    f"| {ms(t['mean'])} ± {ms(t['stddev'])} |"
)
EOF
)")
done

{
    echo "# convert benchmark — $(date +%F), commit \`$commit\`, environment v$TRANSF_ORM_BENCH_ENV"
    echo
    echo "Environment: see [env.md](env.md). Protocol: see [benches/README.md](../../README.md)."
    echo
    echo "| Models | Schema (KB) | Instructions (M, median) | Instr. spread | Peak heap (MB) | Heap / schema | Max RSS (MB) | Time, mean ± σ (ms, indicative) |"
    echo "|---:|---:|---:|---:|---:|---:|---:|---:|"
    printf '%s\n' "${summary_rows[@]}"
} > "$out/summary.md"

echo
cat "$out/summary.md"
echo
echo "Results written to $out/"
