# Plan TABS-REORDER

Date: 2026-12-26 · Target: macOS Apple Silicon · Budget: estimate $0.25, cap $0.30

## Goal

Drag-reorder document tabs and detach a tab into the existing second native window as its own
document window, without losing document state (content, dirty flag, undo history, view) and
without regressing tab focus or dirty indicators.

## Recon findings

- Tab strip: `crates/ui-egui/src/chrome/status_bar.rs:50-100` (framework::doc_tabs) builds
  `craft_ui_widgets::tabs::DocumentTabs<u64>` from `session.documents()` (uid, title, dirty).
- The widget (craft-libs rev 48083dd, `crates/ui-widgets/src/tabs/document.rs`) already supports
  `.reorderable(true)` (drag + Cmd+]/Cmd+[), `.tear_off(true)`, and emits
  `Reordered { documents, before }` and `TornOff { documents, at }`. The host ignores them.
- Session: `crates/engine/src/lib.rs` `docs: Vec<DocState>`, `active: Option<usize>`; commands
  `file.activate` / `file.close` in `crates/engine/src/cmd/file/registry.rs:108-116`.
- Second OS window already exists (`window.newWindow` / `window.split`, `crates/ui-egui/src/app.rs:430-491`),
  drawn via `ctx.show_viewport_immediate(second_window_viewport(), ...)` using pane 1 view state
  (`view_key = uid ^ 1<<63`). Today it is a second *view of the active document*, not a document host.
- Gap 29 (`docs/gaps.md:302`) is this feature.

## Design decisions

- `file.reorder {order: [uid…]}` (engine, noundo): permutation of open docs; reorders
  `Session.docs`, keeps the same document active (by uid). Errors leave order unchanged.
- `window.detachDocument {uid? | index?}` / `window.attachDocument {}` (UI_COMMANDS, in
  ui_commands.rs + menus/run.rs + menus/state.rs): `DesignApp.detached: Option<u64>` hosts that
  document in the second native window. Mutually exclusive with `second_window` (view mode) and
  `split`; setting one clears the other (detach reattaches when `window.newWindow on` or
  `window.split on` runs).
- Detaching the active document moves main-window active to a remaining doc (next, else previous);
  if none remain, session active becomes None (new `Session::clear_active`).
- Detached window: title = document title; top band with a `DocumentTabs` strip of that single
  tab (dirty mark, close button; `.reorderable(true).tear_off(true)`); canvas below drawn with
  session active temporarily switched to the detached document (and restored after the viewport
  pass), reusing pane 1 view state/canvas cache. Dragging its tab out (`TornOff`) or closing the
  window (red button) runs reattach, not close — no state lost. Closing the document itself still
  works through the tab's close button / `file.close` and clears `detached`.
- Main window tab strip excludes the detached uid; `file.activate`/close index mapping still uses
  the full `Session.docs` list.
- No new widget crate work: the reusable widget lives in craft-libs and already emits the events.

## Tasks

1. `explore` — done (findings above).
2. `general` — implement engine `file.reorder` + `Session::clear_active` + window-active swap API;
   UI commands `window.detachDocument` / `window.attachDocument`; wire tab strip
   `reorderable(true).tear_off(true)` and handle `Reordered`/`TornOff`; host detached document in
   second viewport; tests; update `docs/gaps.md` gap 29; manual verification notes.
3. `reviewer` — adversarial review of document state/focus survival, dirty indicator, tab focus.
4. `verifier` — targeted tests, clippy, fmt, `cargo xtask layers`.

## Acceptance

- Tabs reorder by drag (and Cmd+]/Cmd+[) with active document and dirty state kept.
- Dragging a tab off the strip detaches it into its own window with content, dirty flag, undo
  history and view intact; main window keeps the remaining tabs; closing/tearing the detached
  window returns the tab to the main strip.
- No regression in tab focus (click/overflow pick still activates the same document) and dirty
  indicator (`modified` mark still follows `is_dirty()`).
