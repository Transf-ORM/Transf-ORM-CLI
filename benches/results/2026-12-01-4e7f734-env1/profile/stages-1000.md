# Profile — 1000 models (781.9 KB)

## Instructions: 1,065.8 M

| Stage | Instructions (M) | Share |
|---|---:|---:|
| Parsing (pest) | 416.5 | 39.1 % |
| AST (parser.rs) | 72.2 | 6.8 % |
| Resolution into the pivot (resolver.rs) | 186.1 | 17.5 % |
| Canonical JSON (to_canonical_json) | 351.8 | 33.0 % |
| Rest: startup, reading, printing, freeing | 39.2 | 3.7 % |

## Peak heap: 65.95 MB (82.4× the schema)

Allocations still alive at the peak, by the stage that made them.

| Stage | MB at the peak | Share |
|---|---:|---:|
| JSON tree (serde_json::Value) | 51.19 | 77.6 % |
| JSON text (String) | 8.39 | 12.7 % |
| Pivot (resolver.rs) | 5.49 | 8.3 % |
| Input file | 0.80 | 1.2 % |
| Other | 0.07 | 0.1 % |
| AST (parser.rs) | 0.00 | 0.0 % |
| Parse tree (pest) | 0.00 | 0.0 % |
