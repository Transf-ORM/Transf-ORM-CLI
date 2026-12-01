# Profile — 5000 models (3926.2 KB)

## Instructions: 7,356.7 M

| Stage | Instructions (M) | Share |
|---|---:|---:|
| Parsing (pest) | 2,085.1 | 28.3 % |
| AST (parser.rs) | 361.1 | 4.9 % |
| Resolution into the pivot (resolver.rs) | 2,960.8 | 40.2 % |
| Canonical JSON (to_canonical_json) | 1,889.0 | 25.7 % |
| Rest: startup, reading, printing, freeing | 60.7 | 0.8 % |

## Peak heap: 355.92 MB (88.5× the schema)

Allocations still alive at the peak, by the stage that made them.

| Stage | MB at the peak | Share |
|---|---:|---:|
| JSON tree (serde_json::Value) | 255.97 | 71.9 % |
| JSON text (String) | 67.11 | 18.9 % |
| Pivot (resolver.rs) | 28.74 | 8.1 % |
| Input file | 4.02 | 1.1 % |
| Other | 0.07 | 0.0 % |
| AST (parser.rs) | 0.00 | 0.0 % |
| Parse tree (pest) | 0.00 | 0.0 % |
