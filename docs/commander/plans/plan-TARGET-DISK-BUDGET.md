# Plan: TARGET-DISK-BUDGET

Date: 2026-12-28. Host: macOS 27.3.1 (26C91), Apple M1 arm64.
Budget: estimate $0.10, cap $0.25 (monthly remaining $1.68 at start).

## Goal

Add a repository rule that `target/debug` must not exceed 100 GB, and bring the current
`target` folder under that limit by deleting the least essential artefacts (slower rebuilds
are acceptable per operator).

## Findings (reconnaissance)

- `du -sh target` = 108 GB; `target/debug` = 102 GB; `target/wasm32-unknown-unknown` = 6.2 GB.
- `target/debug/build` = 79 GB: 50.6 GiB (unique inodes) is accumulated `*.rcgu.o` object
  files (930,132 files, Dec 25-28, many hardlinked) left in unit `out/` dirs; ~16.4 GiB is
  one executable/test binary per stale unit dir; ~12.3 GiB is rlibs/rmeta.
- `target/debug/incremental` = 21 GB (569 dirs) plus `target/wasm32-unknown-unknown/debug/incremental`
  = 2.5 GB: pure incremental compilation caches.
- No cargo/rustc process running; no repo source needs to change.

## Cleanup (least essential first)

1. Delete incremental caches: `target/debug/incremental`, `target/wasm32-unknown-unknown/debug/incremental`.
2. Delete all `*.rcgu.o` object files under `target/debug/build` (intermediate codegen output;
   cargo rebuilds them when a unit next needs them; the final rlibs/rmeta/binaries stay).
3. Keep rlibs, fingerprints, final binaries, examples, build-script outputs and the wasm build.

## Rule

- `AGENTS.md` (`## This repository` → Paths and conventions): `target/debug` MUST NOT exceed
  100 GB; over budget delete incremental caches, stale unit directories and `*.rcgu.o` first,
  not `cargo clean`.
- Mirror a bullet in `.opencode/agents/commander.md` (Disk discipline) for the Commander agent.

## Verification

- `du -sh target target/debug target/wasm32-unknown-unknown` after cleanup (expect well under 100 GB).
- `cargo check -p xtask`, `cargo build -p xtask`, `cargo test -p designcraft-geom --no-run`
  still succeed after cleanup (proves stale units rebuild from the cleaned tree).
- `git diff AGENTS.md` shows only the new rule bullet.
