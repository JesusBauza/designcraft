# Plan: PARENT-PAGES-REGRESS

Goal: ensure parent page override and independent parent page sizing (#1620) survive save/reopen
on macOS (macOS 27.3.1, Apple M1 arm64).

## Recon findings

- #1620 is parent-page resizing independent of document pages: `layout.parentPageSize`
  (`crates/engine/src/cmd/layout/registry.rs:813`, impl `layout/parents.rs:299`), shared
  `resize_spread_page` in `crates/engine/src/cmd/layout/pages.rs:79-154`. Not an item-override feature.
- Parent item override path: `crates/engine/src/cmd/overrides.rs` (`layout.overrideParentItems`,
  `removeOverrides`, `detachAll`), copying via `object::duplicate_from_sharing_names` with x offset
  `pg.x - ppg.x` from `Document::shown_parent_items` (`crates/doc/src/build.rs:1328-1351`).
- Existing coverage:
  - `crates/engine/src/cmd/parent_resize_tests.rs:158-174` — #1620 native + IDML round-trip (no overrides).
  - `crates/engine/src/cmd/overrides.rs:217-368` — override/remove/detach, base parents, facing pages (no save/reopen).
  - `crates/idml/src/tests.rs:1318` — IDML override round-trip (manually built, no resized parent, no native format).
- Gap: no test combines a resized parent page (#1620) with `layout.overrideParentItems` through the
  native `.designcraft` save/reopen (`cmd::to_bytes` / `cmd::from_bytes`, `crates/engine/src/cmd/file/bytes.rs`).
- Tracker: `gh issue view 1620` is CLOSED; no macOS-labelled open issue names parent page override or
  parent page independent sizing as broken. Related open parent issues (4412 wrap, 4213 add page with
  different size, 4228 form field rename, 3189 override-all page index) are not macOS-labelled and out
  of scope here. (GitHub `gh issue view` ran before context compaction; macOS labels list checked.)

## Tasks (disjoint)

1. `general` — in `crates/engine/src/cmd/overrides.rs` tests module (no other production files unless a
   reproducible bug is found):
   - Probe: resize a parent page via `layout.parentPageSize` (e.g. 400x400 doc page, parent page wider),
     apply parent, add parent frame, override via `layout.overrideParentItems`, then round-trip through
     `crate::cmd::to_bytes` / `crate::cmd::from_bytes` (and IDML via `designcraft_idml` if cheap).
   - If a real bug reproduces (geometry, `overrides` link, `page.overridden`, parent page size, or
     doc page size lost/wrong), fix it minimally and keep the test.
   - Else add regression test `override_and_resized_parent_page_survive_native_save_reopen`: asserts
     after reopen — parent page keeps independent size, doc page keeps its own size, override copy
     keeps `overrides == Some(parent_item)`, `page.overridden` lists the parent item, copy geometry
     equals pre-save, `doc.check()` passes.
   - Do not touch `crates/ui-egui/src/menus/tests.rs` or `crates/ui-egui/src/theme.rs` (other tasks' WIP).
   - Commands: `cargo test -p designcraft-engine --lib override`, `cargo clippy -p designcraft-engine --all-targets -- -D warnings`, `cargo fmt --check`.
2. `reviewer` — adversary review: parent pages vs document pages not conflated; test genuinely fails
   if override link or independent size were dropped; low findings only.
3. `verifier` — run the new test plus `cargo test -p designcraft-engine --lib` targeted filters;
   report commands + results; no full `cargo xtask ci` unless budget allows.

## Budget

Estimate $0.10, cap $0.20. Monthly spend before task: $9.24 / $10.00 (WARN), remaining $0.66.
