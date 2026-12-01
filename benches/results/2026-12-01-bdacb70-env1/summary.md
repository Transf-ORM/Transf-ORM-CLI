# convert benchmark — 2026-12-01, commit `bdacb70`, environment v1

Environment: see [env.md](env.md). Protocol: see [benches/README.md](../../README.md).

| Models | Schema (KB) | Instructions (M, median) | Instr. spread | Peak heap (MB) | Heap / schema | Max RSS (MB) | Time, mean ± σ (ms, indicative) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 7.9 | 10.2 | 0.038 % | 0.71 | 87.8× | 4.9 | 2.79 ± 0.22 |
| 100 | 78.0 | 96.7 | 0.017 % | 6.81 | 85.3× | 11.2 | 17.09 ± 1.12 |
| 1000 | 781.9 | 1,066.4 | 0.011 % | 65.87 | 82.3× | 76.2 | 187.69 ± 4.41 |
| 5000 | 3926.2 | 7,359.6 | 0.001 % | 355.85 | 88.5× | 364.4 | 1408.47 ± 17.43 |
