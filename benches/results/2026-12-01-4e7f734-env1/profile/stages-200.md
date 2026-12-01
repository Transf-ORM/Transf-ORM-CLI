# Profile — 200 models (156.2 KB)

## Instructions: 193.0 M

| Stage | Instructions (M) | Share |
|---|---:|---:|
| Parsing (pest) | 83.4 | 43.2 % |
| AST (parser.rs) | 14.4 | 7.5 % |
| Resolution into the pivot (resolver.rs) | 14.4 | 7.5 % |
| Canonical JSON (to_canonical_json) | 72.4 | 37.5 % |
| Rest: startup, reading, printing, freeing | 8.3 | 4.3 % |

## Peak heap: 13.69 MB (85.6× the schema)

Allocations still alive at the peak, by the stage that made them.

| Stage | MB at the peak | Share |
|---|---:|---:|
| JSON tree (serde_json::Value) | 10.24 | 74.8 % |
| JSON text (String) | 2.10 | 15.3 % |
| Pivot (resolver.rs) | 1.12 | 8.2 % |
| Input file | 0.16 | 1.2 % |
| Other | 0.07 | 0.5 % |
| AST (parser.rs) | 0.00 | 0.0 % |
| Parse tree (pest) | 0.00 | 0.0 % |
