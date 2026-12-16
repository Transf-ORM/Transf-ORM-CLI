# convert benchmark — 2026-12-01, commit `31f19ce`, environment v1

Environment: see [env.md](env.md). Protocol: see [benches/README.md](../../README.md).

| Models | Schema (KB) | Instructions (M, median) | Instr. spread | Peak heap (MB) | Heap / schema | Max RSS (MB) | Time, mean ± σ (ms, indicative) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 7.9 | 10.2 | 0.016 % | 0.71 | 87.8× | 4.8 | 2.67 ± 0.11 |
| 50 | 39.1 | 48.3 | 0.045 % | 3.41 | 85.2× | 7.4 | 8.89 ± 0.58 |
| 100 | 78.0 | 96.7 | 0.094 % | 6.81 | 85.3× | 11.3 | 16.25 ± 0.65 |
| 200 | 156.2 | 193.1 | 0.040 % | 13.62 | 85.1× | 18.4 | 32.91 ± 1.46 |
| 500 | 390.8 | 498.8 | 0.004 % | 32.94 | 82.3× | 39.9 | 92.58 ± 4.90 |
| 1000 | 781.9 | 1,066.4 | 0.019 % | 65.87 | 82.3× | 76.2 | 182.08 ± 4.44 |
