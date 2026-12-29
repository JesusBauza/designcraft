# TARGET-DISK-BUDGET verification

- Date: 2026-12-28
- Host: macOS 27.3.1 (26C91), Apple M1 arm64
- Task: add a 100 GB debug rule and shrink `target` by deleting the least essential artefacts.

## Cleanup performed

- Removed `target/debug/incremental` (21 GB) and `target/wasm32-unknown-unknown/debug/incremental` (2.5 GB):
  incremental compilation caches; rebuilds just get slower.
- Removed 930,132 `*.rcgu.o` object files under `target/debug/build` (50.6 GiB unique-inode accounting):
  intermediate codegen output accumulated across Dec 25-28 builds. Kept rlibs/rmeta, fingerprints,
  final binaries, examples, build-script outputs and `target/debug/designcraft`/`designcraft-cli`.
- No `cargo clean`; no source files changed.

## Sizes (`du -sh`)

| Path | Before | After |
|---|---|---|
| `target` | 108 GB | 34 GB |
| `target/debug` | 102 GB | 31 GB |
| `target/wasm32-unknown-unknown` | 6.2 GB | 3.7 GB |

Free space on the volume after: 890 GiB (was 815 GiB).

## Commands run after cleanup

| Command | Result |
|---|---|
| `cargo check -p xtask` | Finished `dev` profile in 3.55s (cached rmeta reused) |
| `cargo build -p xtask` | Finished in 0.88s |
| `cargo test -p designcraft-geom --no-run` | Compiled + linked the test unit in 5.54s (`target/debug/build/designcraft-geom/20aa7a3201d626f5/out/designcraft_geom-...`), proving deleted `.rcgu.o` are rebuilt on demand |
| `du -sh target target/debug` after builds | 34 GB / 31 GB |

## Rule added

- `AGENTS.md`: "Build cache budget: `target/debug` MUST NOT exceed 100 GB (`du -sh target/debug`). When it does,
  delete the least essential pieces first — `target/debug/incremental`, stale unit directories under
  `target/debug/build`, and `*.rcgu.o` object files — not `cargo clean`; slower rebuilds are acceptable."
- `.opencode/agents/commander.md` (untracked agent config): matching Disk discipline bullet.
- Not run: `cargo xtask ci` (documentation/metadata-only change plus cache deletion; no crate code touched).
