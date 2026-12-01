# convert benchmark — 2026-12-01, commit `4e7f734`, environment v1

Environment: see [env.md](env.md). Protocol: see [benches/README.md](../../README.md).

| Models | Schema (KB) | Instructions (M, median) | Instr. spread | Peak heap (MB) | Heap / schema | Max RSS (MB) | Time, mean ± σ (ms, indicative) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 7.9 | 10.2 | 0.004 % | 0.71 | 87.8× | 4.8 | 2.67 ± 0.13 |
| 50 | 39.1 | 48.3 | 0.041 % | 3.41 | 85.2× | 7.4 | 8.61 ± 0.42 |
| 100 | 78.0 | 96.8 | 0.009 % | 6.81 | 85.3× | 11.2 | 17.53 ± 1.74 |
| 200 | 156.2 | 193.1 | 0.057 % | 13.62 | 85.1× | 18.3 | 32.97 ± 1.96 |
| 500 | 390.8 | 498.8 | 0.015 % | 32.94 | 82.3× | 39.9 | 90.86 ± 2.02 |
| 1000 | 781.9 | 1,066.4 | 0.015 % | 65.87 | 82.3× | 76.3 | 184.43 ± 4.25 |
