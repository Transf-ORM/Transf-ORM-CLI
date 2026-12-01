#!/usr/bin/env bash
# Run the benchmark in the reference environment (benches/env/Dockerfile).
#
# This is the only supported way to produce results: same image, same tools,
# same binary on every machine. Protocol: see benches/README.md.
#
# Usage:  bash benches/bench.sh [sizes...]          (default: see run.sh)
# Env:    ENGINE        docker (default) or podman
#         BENCH_CPUSET  CPU the measurement is pinned to (default 2)
#         BENCH_CACHE   host folder for the cargo registry and build
#                       (default ~/.cache/transf-orm-bench)
#         RUNS, WARMUP, RSS_RUNS, INSTR_RUNS   passed to run.sh

set -euo pipefail

cd "$(dirname "$0")/.."

ENGINE=${ENGINE:-docker}
CPUSET=${BENCH_CPUSET:-2}
CACHE=${BENCH_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/transf-orm-bench}

command -v "$ENGINE" >/dev/null || { echo "error: $ENGINE is required" >&2; exit 1; }

# Instruction counts depend on the instruction set: the reference is x86-64.
if [ "$(uname -m)" != x86_64 ]; then
    echo "error: the reference environment needs an x86-64 host (this one is $(uname -m))" >&2
    exit 1
fi

# The image tag is derived from the Dockerfile: editing it builds a new image.
tag=$(sha256sum benches/env/Dockerfile | cut -c1-12)
image="transf-orm-bench:$tag"
if ! "$ENGINE" image inspect "$image" >/dev/null 2>&1; then
    echo "==> Building the reference image $image"
    "$ENGINE" build -t "$image" benches/env
fi
image_id=$("$ENGINE" image inspect -f '{{.Id}}' "$image")

mkdir -p "$CACHE/cargo" "$CACHE/target" benches/results

# Git runs on the host: .git is not always reachable from the container
# (worktrees, submodules).
commit=$(git rev-parse --short HEAD)
dirty=no
git diff --quiet HEAD -- crates Cargo.toml Cargo.lock benches || dirty=yes

# The sources are mounted read-only; only benches/results/ is writable.
common=(
    --rm
    --user "$(id -u):$(id -g)"
    -e HOME=/tmp
    -e CARGO_HOME=/cache/cargo
    -e CARGO_TARGET_DIR=/cache/target
    -v "$PWD:/src:ro"
    -v "$CACHE:/cache"
)

echo "==> Fetching dependencies and building (network, all CPUs)"
"$ENGINE" run "${common[@]}" "$image" \
    sh -c 'cargo fetch --locked && cargo build --release --locked --quiet'

echo "==> Measuring (no network, pinned on CPU $CPUSET, 4 GB of memory)"
"$ENGINE" run "${common[@]}" \
    --network none \
    --cpuset-cpus "$CPUSET" \
    --memory 4g --memory-swap 4g \
    -e CARGO_NET_OFFLINE=true \
    -e BENCH_IMAGE="$image" \
    -e BENCH_IMAGE_ID="$image_id" \
    -e BENCH_CPUSET="$CPUSET" \
    -e BENCH_COMMIT="$commit" \
    -e BENCH_DIRTY="$dirty" \
    -e SCHEMA_DIR=/tmp/schemas \
    -e RUNS -e WARMUP -e RSS_RUNS -e INSTR_RUNS \
    -v "$PWD/benches/results:/src/benches/results" \
    "$image" bash benches/run.sh "$@"
