# Plan ALPHA-THREADING

Date: 2026-12-26 · Host: macOS 27.3.1 (26C91), Apple M1 (arm64) · Budget: estimate $0.35, cap $0.50

## Intake

- Classification: bugfix (alpha gate blocker, docs/gaps.md gap 0, #165; related closed #140/#194/#352).
- Observable result: a document made with `primaryTextFrame: true` no longer loses the pages asked for at
  document setup on the first edit, and no page is treated as removable capacity unless Smart Text Reflow
  added it itself.
- Host evidence: on `main` + working tree, macOS 27.3.1 arm64, via control channel (`target/debug/designcraft
  --sample --control 7979`, isolated `DESIGNCRAFT_CONFIG_DIR`):
  - `file.new {pages:1, primaryTextFrame:true}` → `text.insert` long → 3 pages; `layout.pages.delete [2]`
    → 2 pages; unrelated `frame.create` → stays 2 pages; delete again → 1 page. So #165's "deleted pages
    come back" is already fixed on this tree (PR #459 reflow holds).
  - Open bug #3407 reproduced: `file.new {pages:8, facingPages:true, primaryTextFrame:true}` → 8 pages;
    `frame.create {rect:[40,40,380,120], content:"text"}` → **1 page**. Same collapse on the first
    `text.insert` (short text → 1 page; long text fitting 3 pages → 3 pages). `layout.parents.new` and
    `layout.pages.applyParent` repeat it per #3407.

## Root cause

- `Document::new` (`crates/doc/src/build.rs:248-278`) gives every setup page an empty primary frame in
  the primary story. `Session::smart_reflow` (`crates/engine/src/lib.rs:1764-1855`) runs after every
  undoable command; with no overset it enters the `empty_tail` branch (`:1821-1822,1832-1848`) and deletes
  trailing pages whose only objects are empty frames of the primary story. Nothing distinguishes pages
  autoflow added from pages created by `file.new` ("removable capacity", #3407).
- `autoflow()` (`crates/engine/src/cmd/place_text.rs:426-597`) only knows the `PageId`s it added in the
  current call (`new_pages`, `:437,544`), used to prune its own empty tail frames (`:548-577`); the
  provenance is lost afterwards.
- Additional guard needed: after a no-op prune pass `smart_reflow` still replaces `st.doc` with a clone
  and bumps revision (`:1849-1854`; cf. #4745/#5004). Skipping the assignment when nothing was pruned
  avoids adding that no-op for multi-page primary documents.

## Fix

- `designcraft-doc` (`crates/doc/src/lib.rs`): add a `#[serde(skip)] pub reflow_added_pages:
  BTreeSet<PageId>` to `DocSettings` (default empty; not serialized, so saved/opened pages are the
  user's). In `Document::delete_pages` (`crates/doc/src/build.rs:838`) drop deleted page ids from it.
  No other constructor changes: `DocSettings` literals outside the crate use `..Default::default()` and
  IdML builds it with `DocSettings::default()`.
- `designcraft-engine`:
  - `add_flow_pages` (`crates/engine/src/cmd/place_text.rs:624-650`) records the `PageId`s `insert_pages`
    returns in `d.settings.reflow_added_pages`.
  - `smart_reflow` prune loop (`crates/engine/src/lib.rs:1832-1848`) breaks unless the trailing page's id
    is in `reflow_added_pages`, and returns without replacing `st.doc` when no page was pruned.
- Regression test in `crates/engine/tests/primary_reflow.rs`: new document `pages: 8, primaryTextFrame:
  true` keeps 8 pages and 8 primary frames through `frame.create`, `layout.parents.new`,
  `layout.pages.applyParent`, and a short `text.insert`; a doc with 1 page that autoflows pages still
  prunes reflow-added pages when its text is deleted (existing tests also guard this). Must fail before the
  fix (8 → 1) and pass after.

## Tasks

1. explore: done (recon + control-channel repro; file:line above).
2. general (high): apply the minimal fix + regression test; red before fix, green after; fmt/clippy/targeted
   tests.
   Scope: `crates/doc/src/lib.rs`, `crates/doc/src/build.rs`, `crates/engine/src/cmd/place_text.rs`,
   `crates/engine/src/lib.rs`, `crates/engine/tests/primary_reflow.rs`. No commits, no unrelated edits.
3. reviewer (max): review diff; confirm normal autoflow and manual threading (`text.thread`, ports,
   loaded-text cursor) unchanged; PASS/FAIL with file:line findings.
4. verifier: `cargo test -p designcraft-engine --test primary_reflow`, `--lib place_text`,
   `cargo test -p designcraft-doc --lib`, clippy, fmt, `cargo xtask layers`, `cargo xtask ci` (report any
   pre-existing unrelated failure with evidence).

## Acceptance

- 8-page `file.new {primaryTextFrame:true}` document keeps all pages through unrelated edits (#3407).
- Reflow-added pages are still pruned when the primary story text is deleted (existing tests).
- Manual threading unchanged (`text.thread` tests).
- Regression test fails before the fix and passes after.

## Risk cleanup (2026-12-27)

- Provenance keyed per `(PageId, StoryId)` so a page autoflow added for one story is not pruned
  when another manually threaded story becomes primary; regression test added (red 2 vs 3).
- IDML/non-native drop documented (IDML carries no `primary_story`, so no reflow pruning).
- `docs/gaps.md` gap 0 marked Done + revision row; `ROADMAP.md` progress line; tracker #3407 and
  commit/PR left to the operator.
