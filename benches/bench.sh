#!/usr/bin/env bash
# Run the benchmark in the reference environment (benches/compose.yaml).
#
# This is the only supported way to produce results: same image, same tools,
# same resources and the same binary on every machine. Protocol: see
# benches/README.md.
#
# Usage:  bash benches/bench.sh [sizes...]          measure (default: see run.sh)
#         bash benches/bench.sh profile [sizes...]  profile (default: see profile.sh)
# Env:    ENGINE        docker (default) or podman
#         BENCH_CPUSET  CPU the measurement is pinned to (default 2)
#         BENCH_CACHE   host folder for the cargo registry and build
#                       (default ~/.cache/transf-orm-bench)
#         RUNS, WARMUP, RSS_RUNS, INSTR_RUNS   passed to run.sh

set -euo pipefail

cd "$(dirname "$0")/.."

ENGINE=${ENGINE:-docker}
service=bench
if [ "${1:-}" = profile ]; then
    service=profile
    shift
fi
command -v "$ENGINE" >/dev/null || { echo "error: $ENGINE is required" >&2; exit 1; }

# Instruction counts depend on the instruction set: the reference is x86-64.
if [ "$(uname -m)" != x86_64 ]; then
    echo "error: the reference environment needs an x86-64 host (this one is $(uname -m))" >&2
    exit 1
fi

# What compose cannot know by itself: the host user (so results belong to
# them), the cache folder, and the commit (git runs on the host because .git is
# not always reachable from the container: worktrees, submodules).
export BENCH_UID BENCH_GID BENCH_CACHE BENCH_COMMIT BENCH_DIRTY BENCH_IMAGE_ID
BENCH_UID=$(id -u)
BENCH_GID=$(id -g)
BENCH_CACHE=${BENCH_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/transf-orm-bench}
BENCH_COMMIT=$(git rev-parse --short HEAD)
BENCH_DIRTY=no
git diff --quiet HEAD -- crates Cargo.toml Cargo.lock benches ':!benches/results' || BENCH_DIRTY=yes
mkdir -p "$BENCH_CACHE" benches/results

compose=("$ENGINE" compose -f benches/compose.yaml)

echo "==> Building the reference image"
"${compose[@]}" build --quiet prepare
BENCH_IMAGE_ID=$("$ENGINE" image inspect -f '{{.Id}}' transf-orm-bench:env1)

echo "==> Fetching dependencies and building (network, all CPUs)"
"${compose[@]}" run --rm prepare

echo "==> Running $service (no network, one pinned CPU, 4 GB of memory)"
"${compose[@]}" run --rm --no-deps "$service" "$@"
