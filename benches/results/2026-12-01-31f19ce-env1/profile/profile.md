# Profile of `convert` — 2026-12-01, commit `31f19ce`, environment v1

Where the instructions and the peak heap of `transf-orm convert --from prisma` go, stage by
stage, at 200, 1,000 and 5,000 models. Method: see [benches/README.md](../../../README.md),
"Profiling". Raw data: `stages-<n>.md`, `cpu-<n>.txt`, `heap-<n>.txt`.

## Instructions

| Stage | 200 models | 1,000 models | 5,000 models | Growth 1,000 → 5,000 |
|---|---:|---:|---:|---:|
| Parsing (pest) | 83.4 M (43.2 %) | 416.5 M (39.1 %) | 2,085.1 M (28.3 %) | ×5.0 |
| AST (`parser.rs`) | 14.4 M (7.5 %) | 72.2 M (6.8 %) | 361.1 M (4.9 %) | ×5.0 |
| Resolution (`resolver.rs`) | 14.4 M (7.4 %) | 186.2 M (17.5 %) | 2,961.0 M (40.2 %) | **×15.9** |
| Canonical JSON | 72.4 M (37.5 %) | 351.8 M (33.0 %) | 1,889.0 M (25.7 %) | ×5.4 |
| Rest | 8.4 M (4.3 %) | 39.3 M (3.7 %) | 60.7 M (0.8 %) |  |
| **Total** | **193.0 M** | **1,066.0 M** | **7,356.8 M** | ×6.9 |

- Every stage grows linearly, **except the resolution, which is quadratic**: ×12.9 from 200
  to 1,000 models and ×15.9 from 1,000 to 5,000, for ×5 models each time. It explains the
  superlinear total seen in the first benchmark (×6.9 for ×5 models).
- Cause, in `crates/core/src/importer/prisma/resolver.rs`: for **each** model, the resolver
  scans **all** relations (`rel_infos.iter().filter(|r| r.owner == raw.name …)`, lines
  204 and 215-216) and, for each relation, **all** models (`raw_models.iter().find(|m|
  m.name == …)`, lines 167 and 220-222). With one relation per model, that is n² string
  comparisons (`slice::cmp`: 88.9 M instructions at 1,000 models).
- At realistic sizes (≤ 200 models), parsing and JSON dominate: 81 % of the instructions.

## Peak heap

| Stage that allocated what is alive at the peak | 200 models | 1,000 models | 5,000 models |
|---|---:|---:|---:|
| **JSON tree (`serde_json::Value`)** | 10.24 MB (74.8 %) | 51.19 MB (77.6 %) | 255.97 MB (71.9 %) |
| JSON text (`String`) | 2.10 MB (15.3 %) | 8.39 MB (12.7 %) | 67.11 MB (18.9 %) |
| Pivot (`resolver.rs`) | 1.12 MB (8.2 %) | 5.49 MB (8.3 %) | 28.74 MB (8.1 %) |
| Input file | 0.16 MB (1.2 %) | 0.80 MB (1.2 %) | 4.02 MB (1.1 %) |
| **Peak** | **13.69 MB (85.6×)** | **65.95 MB (82.4×)** | **355.92 MB (88.5×)** |

(× = peak heap / schema size.)

- The peak happens while the canonical JSON is written. At that moment the pest parse tree
  and the AST are already freed.
- **Three quarters of the peak is an intermediate `serde_json::Value` tree.**
  `Schema::to_canonical_json` (`crates/core/src/pivot/mod.rs:210`) converts the whole pivot
  into a `Value` only to get sorted keys (`Value` stores objects in a `BTreeMap`), then
  writes the whole text into a `String`, then prints it. The `Value` tree is about 9× the
  size of the pivot it copies.
- The pivot itself, the data the tool actually needs, is only 8 % of the peak.

## CPU or memory?

The mentor asked whether optimizing CPU or memory would have more impact.

| | Memory: JSON without the `Value` tree | CPU: linear resolution |
|---|---|---|
| Change | serialize the pivot directly in sorted key order, and write it to stdout through a buffer instead of a `String` | index models and relations by name (`HashMap`) instead of scanning them |
| Expected effect (estimate) | peak heap at 1,000 models from 65.9 MB to ~15 MB without the `Value` tree (~19× the schema), to ~7 MB if the text is also streamed (~8×) | resolution back to linear: ~72 M instead of 186 M instructions at 1,000 models (−11 % of the total), ~−35 % of the total at 5,000 |
| Side effect | the `Value` tree is also a large part of the JSON stage's instructions and `malloc` / `free`: fewer instructions too (up to 33 % of the total at 1,000) | none on memory |
| Impact at realistic sizes (≤ 200 models) | the same reduction (÷4 without streaming, ÷10 with it) at every size | small: the resolution is 7.5 % at 200 models |

The estimates come from the profile; they must be confirmed with `bench.sh` after each
change. In particular, once the `Value` tree is gone, the peak may move to the parsing
stage (pest tree + AST), which is not visible in this profile.

**Recommendation: memory first.** One local change in `to_canonical_json` targets three
quarters of the peak heap and part of the instructions, at every schema size, and the
output must stay byte-identical (checked by the existing tests and by comparing the
pivot of `test.prisma`). It also matters most for the server mode, where several
conversions share one machine. Then make the resolution linear, so large schemas stay
predictable.

Proposed target, to agree with the mentor: **peak heap ≤ 20× the schema size** (today
82–88×), measured by `bench.sh`; then ≤ 10× if the output is streamed.
