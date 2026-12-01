# Measurement environment

## Reference environment (identical on every machine)

| | |
|---|---|
| Environment version | 1 ([benches/env/Dockerfile](../../env/Dockerfile)) |
| Image | `transf-orm-bench:0da9ae0e2104` |
| Image id | `sha256:22671e440f42f77348047eaeb7c8d186fb883fe4bab8bbbc22638a9884dd44ea` |
| Debian snapshot | 20261201T000000Z |
| OS (image) | Debian GNU/Linux 13 (trixie) |
| rustc | rustc 1.99.1 (58cf8f9c3 2026-10-13) |
| valgrind | valgrind-3.24.0 |
| hyperfine | hyperfine 1.19.0 |
| Commit | `bdacb70` |
| Binary | 3755304 bytes, sha256 `48f7ba80d230dab2` |

## Host (affects time only)

| | |
|---|---|
| Date | 2026-12-01 09:57:55 UTC |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX |
| Logical CPUs / pinned on | 20 / 2 |
| RAM | 31.1 GB |
| Kernel | 7.2.8-200.fc44.x86_64 |
| CPU governor | powersave |
| Runs | time: 30 (+ 3 warmup); instructions: 3; max RSS: 5 (max kept) |
