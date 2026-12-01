# Benchmark protocol — `convert`

This folder measures how `transf-orm convert` behaves as the schema grows, on Prisma
schemas of increasing size, **always in the same environment**.

```bash
bash benches/bench.sh                 # 10, 50, 100, 200, 500 and 1,000 models
bash benches/bench.sh 10 100          # only some sizes
bash benches/bench.sh 5000            # stress size
RUNS=50 bash benches/bench.sh         # more time runs
ENGINE=podman bash benches/bench.sh   # Podman instead of Docker
```

Requirements on the host: Docker with the compose plugin (or Podman with `podman compose`)
and git, on an x86-64 machine. Everything else (Rust toolchain,
valgrind, hyperfine, Python, GNU time) comes from the reference image. A full run takes
about 5 minutes on a recent laptop, mostly valgrind on the largest schema.

The same run happens in CI (`.github/workflows/bench.yml`) on every pull request that
changes `benches/`, and on demand from the Actions tab ("Benchmark" → "Run workflow").

## Environment

Before environment v1 (2026-12-01), results were measured directly on a developer's
laptop: another machine, or the same one after a system update, could not reproduce
them. Every measurement now runs in a **reference environment** defined by two files:

- [`env/Dockerfile`](env/Dockerfile) pins the **software**;
- [`compose.yaml`](compose.yaml) pins **how the measurement runs**: resources, isolation,
  mounts.

| | How it is fixed |
|---|---|
| OS, Rust toolchain | `rust:1.99.1-slim-trixie` image, pinned by digest |
| valgrind, hyperfine, Python, GNU time | Debian packages installed from `snapshot.debian.org` at a fixed date: rebuilding the image later installs the same versions |
| Build | compose service `prepare`: `cargo build --release --locked` inside the image, with the same paths everywhere. The same commit gives the same binary (its sha256 is recorded) |
| Measurement | compose service `bench`: no network, pinned on one CPU (`BENCH_CPUSET`, default 2), 4 GB of memory without swap, sources mounted read-only, only `benches/results/` writable |

`bench.sh` only fills in what compose cannot know (host user, cache folder, commit) and
runs the two services. `run.sh` and `compose.yaml` refuse to run without it.

Any change to `env/Dockerfile` or `compose.yaml` is a new environment: bump
`BENCH_ENV_VERSION` in the Dockerfile. The version is part of the result folder's name,
and results of different versions are not compared.

### What the environment fixes, and what it cannot

The environment makes the software, the binary and the resources identical; it cannot
make the **processor** identical. So:

- **instructions** and **peak heap**, which only depend on the binary and its input, are
  the same on every machine: they are the reference metrics;
- **time** depends on the host CPU and stays indicative.

Measured on 2026-12-01, same commit, on a laptop and on a GitHub Actions runner:

| Models | Instructions (laptop / CI) | Peak heap (laptop / CI) | Time (laptop / CI) |
|---:|---|---|---|
| 100 | 96.7 M / 96.7 M | 6.81 MB / 6.81 MB | 17.1 ms / 17.5 ms |
| 1,000 | 1,066.4 M / 1,066.4 M | 65.87 MB / 65.87 MB | 187.7 ms / 199.1 ms |

## What is measured

| Metric | Tool | Depends on the machine? | Role |
|---|---|---|---|
| **Instructions** executed | valgrind cachegrind (`I refs`), median of 3 runs | no | **reference metric for CPU work** |
| **Peak heap** (bytes allocated at the peak) | valgrind DHAT (`At t-gmax`) | no | **reference metric for memory** |
| Max RSS (resident memory) | GNU `time -f %M`, max of 5 runs | slightly (kernel, page size) | includes the binary and the stack, close to what the user sees |
| Wall time | hyperfine, 30 runs + 3 warmup, `--shell=none`, stdout discarded | **yes** | indicative, only compared on the same host |

Instructions and peak heap are the metrics to compare between commits, machines and
dates: they only depend on the binary and its input.

- **Peak heap** is fully deterministic: identical to the byte between runs.
- **Instructions** vary by about 0.02–0.04 % between runs, because Rust's `HashMap` uses a
  random seed per process. The spread is reported in the summary.

The command is `convert --from prisma <schema>`; `--from` keeps it from stopping on the
ORM-detection prompt. It covers process startup, reading the file, the Prisma importer
(pest parsing + AST → pivot) and serializing the canonical JSON pivot.

## Input schemas

`benches/gen_schema.py <n>` generates a valid Prisma schema with `n` models. The output
is **deterministic**, so two measurements made months apart run on identical input.

Each model has 12 scalar fields covering the importer's common paths:

- `@id`, `@unique`, `@default` (autoincrement, uuid, now, literals, enum values) and `@updatedAt`;
- `@map` and `@db.*` hints;
- optional fields, arrays, `Json`, `Decimal`, and a field typed by one of 3 shared enums.

Each model also has a relation to the previous model (with `onDelete`) and its
back-relation, a `@@map` and two `@@index`. One model in ten adds a compound
`@@unique`.

| Models | Size | Role |
|---:|---:|---|
| 10 | ~8 KB | small project (`test.prisma` is 9.4 KB); mostly measures process startup |
| 50 | ~39 KB | medium open-source product: documenso has 58 models |
| 100 | ~78 KB | large open-source product: cal.com has 100 models |
| 200 | ~156 KB | very large application |
| 500 | ~390 KB | upper bound of real schemas |
| 1,000 | ~780 KB | beyond real schemas; shows the growth trend |

Model counts of real schemas: `schema.prisma` of documenso and cal.com on GitHub, counted
on 2026-12-01. **5,000 models** (~3.9 MB) is no longer measured by default: it is a stress
case only, run explicitly with `bash benches/bench.sh 5000`.

The schemas are generated inside the container and never written to the repository.

The script checks that `convert` succeeds on every schema before measuring it: a failing
conversion would otherwise be measured as a fast run.

## Results

Each run writes a folder `benches/results/<YYYY-MM-DD>-<commit>-env<version>/`, **which is
committed**:

| File | Content |
|---|---|
| `summary.md` | one row per size: schema size, instructions and their spread, peak heap, heap / schema size, max RSS, time |
| `env.md` | the reference environment (version, image, tool versions, commit, binary hash) and the host (CPU, pinned CPU, RAM, kernel, governor) |
| `hyperfine-<n>.json` | raw hyperfine export, with every individual run time |

### Reading the results

- Look at **how instructions and peak heap grow between sizes**. If ×10 models costs about
  ×10 instructions, the work is linear; anything clearly above points to a quadratic step.
- **Heap / schema** is the memory cost per byte of input. It should stay flat as the
  schema grows.
- At 10 models, instructions and time are dominated by process startup.
- For time, a σ larger than ~10 % of the mean means the host was not quiet: rerun.

### Comparing two measurements

- **Instructions and peak heap**: comparable between any two runs of the **same
  environment version**, whatever the machine. A change in peak heap is real; a change in
  instructions is real beyond the reported spread (take 0.1 % as the noise floor).
- **Time**: only between two runs on the same host (same `Host` section in `env.md`).

### Before environment v1

`results/2026-11-12-0de65ad/` was measured on a laptop, outside any controlled
environment (`machine.md`). It is kept as history but is not comparable with the results
of environment v1 and later.

## Profiling

```bash
bash benches/bench.sh profile                # 200 and 1,000 models
bash benches/bench.sh profile 1000 5000      # other sizes
```

`profile.sh` runs in the same environment as the measurement (compose service `profile`,
same isolation and resources), on a separate build with line tables
(`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`, in its own target folder): the measured
binary is not touched. For each size it writes, in
`benches/results/<date>-<commit>-env<version>/profile/`:

| File | Content |
|---|---|
| `stages-<n>.md` | instructions and peak heap split by stage (parsing, AST, resolution, JSON, rest) |
| `cpu-<n>.txt` | callgrind, inclusive instructions per function (`callgrind_annotate --inclusive=yes`) |
| `heap-<n>.txt` | heaptrack, the 15 call sites that hold the most memory at the peak |

How the stages are measured:

- **Instructions**: one callgrind run per stage, collecting only inside the stage's entry
  function (`--toggle-collect`): `pest::parser_state::state` (parsing), `parse_model_block`
  and the other `parser.rs` functions (AST), `parse_schema` minus those two (resolution,
  inlined into `parse_schema`), `Schema::to_canonical_json` (JSON). The rest is the total
  minus `parse_schema` and `to_canonical_json`.
- **Peak heap**: heaptrack lists the allocations alive at the peak with their backtrace;
  each one goes to the innermost stage found in it.

## Known limits

- **Synthetic schemas**: they are regular and cover the common Prisma attributes, but not
  views, multi-schema, `Unsupported` types or deep nesting.
- **Time is not reproducible across machines**, even in the reference environment: the CPU
  differs. That is why instructions and peak heap are the reference metrics.
- **Instructions are not time**: they ignore cache misses and memory latency. A change that
  reduces allocations can save more time than its instruction count suggests.
- **x86-64 hosts only**: instruction counts depend on the instruction set, so `bench.sh`
  refuses to run on ARM (Apple Silicon); use the CI workflow instead.
- **Not covered**: only `convert` (Prisma → pivot JSON) is measured. Exporters and the
  server mode will need their own protocol.
