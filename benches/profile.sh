#!/usr/bin/env bash
# Profile `transf-orm convert`: where the instructions and the peak heap go,
# stage by stage.
#
# Runs inside the reference environment (benches/compose.yaml): start it with
# `bash benches/bench.sh profile [sizes...]`, not directly. See benches/README.md,
# "Profiling".
# Output: benches/results/<YYYY-MM-DD>-<commit>-env<version>/profile/
#
# Usage:  bash benches/bench.sh profile [sizes...]    (default: 200 1000)

set -euo pipefail

cd "$(dirname "$0")/.."

if [ -z "${TRANSF_ORM_BENCH_ENV:-}" ]; then
    echo "error: run the profiler through the reference environment: bash benches/bench.sh profile" >&2
    exit 1
fi

SIZES=("$@")
[ ${#SIZES[@]} -eq 0 ] && SIZES=(200 1000)
SCHEMA_DIR=${SCHEMA_DIR:-benches/schemas}
commit=${BENCH_COMMIT:?set by benches/bench.sh}
out="benches/results/$(date +%F)-$commit-env$TRANSF_ORM_BENCH_ENV/profile"
mkdir -p "$out" "$SCHEMA_DIR"

# A separate build with line tables, so that profiles point at source lines.
# It does not touch the binary measured by run.sh.
echo "==> Building the profiling binary (release + line tables)"
export CARGO_TARGET_DIR=/cache/target-profile CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
cargo build --release --locked --quiet
BIN=$CARGO_TARGET_DIR/release/transf-orm

# Instructions executed inside the given functions only (callgrind
# --toggle-collect). Each pattern must name a function that is called, not
# inlined, and not recursive.
instructions_in() {
    local args=(--tool=callgrind --callgrind-out-file=/dev/null)
    if [ $# -gt 1 ]; then
        args+=(--collect-atstart=no)
        local f
        for f in "${@:2}"; do args+=("--toggle-collect=$f"); done
    fi
    valgrind "${args[@]}" "$BIN" convert --from prisma "$1" 2>&1 >/dev/null |
        sed -n 's/.*Collected :[[:space:]]*//p'
}

for n in "${SIZES[@]}"; do
    schema="$SCHEMA_DIR/models-$n.prisma"
    python3 benches/gen_schema.py "$n" > "$schema"
    "$BIN" convert --from prisma "$schema" > /dev/null
    echo "==> $n models"

    # ── CPU ─────────────────────────────────────────────────────────────────
    total=$(instructions_in "$schema")
    pest=$(instructions_in "$schema" '*pest::parser_state::state::<*')
    ast=$(instructions_in "$schema" '*prisma::parser::parse_model_block*' \
        '*prisma::parser::parse_enum_block*' '*prisma::parser::parse_type_alias*' \
        '*prisma::parser::extract_database_kind*')
    import=$(instructions_in "$schema" '*prisma::parse_schema*')
    json=$(instructions_in "$schema" '*pivot::Schema>::to_canonical_json*')

    valgrind --tool=callgrind --callgrind-out-file="$out/callgrind-$n.out" \
        "$BIN" convert --from prisma "$schema" >/dev/null 2>&1
    callgrind_annotate --inclusive=yes --auto=no --threshold=0.5 "$out/callgrind-$n.out" \
        > "$out/cpu-$n.txt" 2>&1
    rm "$out/callgrind-$n.out"

    # ── Memory ──────────────────────────────────────────────────────────────
    heaptrack -o "/tmp/heaptrack-$n" "$BIN" convert --from prisma "$schema" >/dev/null 2>&1
    heaptrack_print -f "/tmp/heaptrack-$n.gz" -t 1 -p 1 -n 10 -s 3 -a 0 -T 0 \
        > "$out/heap-$n.txt" 2>&1
    heaptrack_print -f "/tmp/heaptrack-$n.gz" -t 0 -p 0 -a 0 -T 0 \
        --flamegraph-cost-type peak -F "/tmp/peak-$n.stacks" > /dev/null 2>&1

    python3 - "$n" "$(stat -c%s "$schema")" "$total" "$pest" "$ast" "$import" "$json" \
        "/tmp/peak-$n.stacks" > "$out/stages-$n.md" <<'EOF'
import sys
n, schema_bytes, total, pest, ast, imp, json, stacks = sys.argv[1:]
total, pest, ast, imp, json = (int(x) for x in (total, pest, ast, imp, json))
schema_bytes = int(schema_bytes)

cpu = [
    ("Parsing (pest)", pest),
    ("AST (parser.rs)", ast),
    ("Resolution into the pivot (resolver.rs)", imp - pest - ast),
    ("Canonical JSON (to_canonical_json)", json),
    ("Rest: startup, reading, printing, freeing", total - imp - json),
]

# Each allocation alive at the peak goes to the innermost stage of its backtrace.
stages = [
    ("serde_json::value::to_value", "JSON tree (serde_json::Value)"),
    ("serde_json::value::ser", "JSON tree (serde_json::Value)"),
    ("to_string_pretty", "JSON text (String)"),
    ("serde_json::ser::", "JSON text (String)"),
    ("resolve_models", "Pivot (resolver.rs)"),
    ("resolve_views", "Pivot (resolver.rs)"),
    ("parse_model_block", "AST (parser.rs)"),
    ("parse_enum_block", "AST (parser.rs)"),
    ("pest::", "Parse tree (pest)"),
    ("read_to_string", "Input file"),
]
heap, peak = {}, 0
for line in open(stacks):
    frames, _, size = line.rstrip().rpartition(" ")
    size = int(size)
    peak += size
    label = "Other"
    for frame in reversed(frames.split(";")):
        hit = next((l for p, l in stages if p in frame), None)
        if hit:
            label = hit
            break
    heap[label] = heap.get(label, 0) + size

print(f"# Profile — {n} models ({schema_bytes / 1024:.1f} KB)\n")
print(f"## Instructions: {total / 1e6:,.1f} M\n")
print("| Stage | Instructions (M) | Share |")
print("|---|---:|---:|")
for name, value in cpu:
    print(f"| {name} | {value / 1e6:,.1f} | {value / total * 100:.1f} % |")
print(f"\n## Peak heap: {peak / 1e6:.2f} MB ({peak / schema_bytes:.1f}× the schema)\n")
print("Allocations still alive at the peak, by the stage that made them.\n")
print("| Stage | MB at the peak | Share |")
print("|---|---:|---:|")
for name, value in sorted(heap.items(), key=lambda kv: -kv[1]):
    print(f"| {name} | {value / 1e6:.2f} | {value / peak * 100:.1f} % |")
EOF
    rm -f "/tmp/heaptrack-$n.gz" "/tmp/peak-$n.stacks"
    cat "$out/stages-$n.md"
    echo
done

echo "Profiles written to $out/"
