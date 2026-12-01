# Measurement environment

## Reference environment (identical on every machine)

| | |
|---|---|
| Environment version | 1 ([benches/env/Dockerfile](../../env/Dockerfile)) |
| Image | `transf-orm-bench:env1` |
| Image id | `sha256:3122883dd1d46ba609b8b2e79ebb88aa57665a6b5b28642df74dcf302a49ec6f` |
| Debian snapshot | 20261201T000000Z |
| OS (image) | Debian GNU/Linux 13 (trixie) |
| rustc | rustc 1.99.1 (58cf8f9c3 2026-10-13) |
| valgrind | valgrind-3.24.0 |
| hyperfine | hyperfine 1.19.0 |
| Commit | `4e7f734` |
| Binary | 3755304 bytes, sha256 `48f7ba80d230dab2` |

## Host (affects time only)

| | |
|---|---|
| Date | 2026-12-01 11:51:17 UTC |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX |
| Logical CPUs / pinned on | 20 / 2 |
| RAM | 31.1 GB |
| Kernel | 7.2.8-200.fc44.x86_64 |
| CPU governor | powersave |
| Runs | time: 30 (+ 3 warmup); instructions: 3; max RSS: 5 (max kept) |
