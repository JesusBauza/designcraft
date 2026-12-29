# Plan MACOS-BASIC-EDITING

Date: 2026-12-28 · Host: macOS 27.3.1 (26C91), Apple M1 (arm64) · Budget: estimate $1.50, cap $3.00
Scope: gap 1 macOS-relevant subset — #187/#238/#160 (context menus), #189 (double-click word selection),
#348 (Paste in Place onto selected page), #212 (RTF paste formatting). No Windows/Linux-only changes.

## Intake

- Observable result: on macOS, pasting copied page objects with Paste in Place after selecting a page
  in the Pages panel lands on that selected page (not page 1 / the spread in view), pasting formatted
  text copied from another application keeps its RTF formatting at a text caret, and the context-menu
  and double-click behaviours reported on macOS are re-verified with evidence or documented as not
  reproducible on Apple Silicon.
- Classification: bugfix batch + verification of closed/duplicate reports.

## Tracker findings

| Issue | State | Finding | Action |
|---|---|---|---|
| #187 right click not working | OPEN, bugfix (macOS M1 Pro 27.0.1 comment) | Already verified NOT reproducible on macOS 27.3.1 M1 (plan-F1-MACOS-TRIAGE): canvas/object/text context menus open from real right-click and Ctrl+click; kittest successor tests cover object/canvas/text menus (`crates/ui-egui/src/canvas/successor_tests.rs:94-230`, `menus/tests.rs:2901-3060`). Re-run tests + live probe. | verify + document not reproducible on Apple Silicon |
| #238 right click no submenus (spell-check) | CLOSED duplicate of #187/#160 | Text context menu with spelling suggestions implemented (`menus/spelling.rs`, tests `menus/spelling/tests.rs:42-80`). | same evidence as #187 |
| #160 right click not working macOS 27 | CLOSED duplicate of #187 | same dispatch path. | same evidence as #187 |
| #189 double-click word selection | CLOSED duplicate of #23, fixed by #84 | Type tool press counting + `text.selectAt` word/line/paragraph/story selection implemented and tested (`canvas/tests.rs:3092-3112`, `tools/src/tests.rs:1491`, `engine/cmd/text/caret.rs:741`). | verify + document not reproducible on Apple Silicon |
| #348 Paste in Place onto selected page | OPEN, bugfix | Defect confirmed in code: `run_with_input` (`crates/ui-egui/src/app/commands.rs:84-90`) targets `canvas::current_spread` (spread under view centre), ignoring the Pages panel selection (`app.ui.pages_selection` / `explicit_selection`). Selecting a page in the Pages panel does not move the view, so paste lands on the visible spread (page 1 for the reporter). | fix + regression test |
| #212 RTF paste formatting | CLOSED (fixed #1344: other apps' text at a caret after copying objects; verified macOS) | External plain-text paste is fixed, but `text/rtf` from the clipboard is never read (`app/clipboard.rs` reads only `text/html` beside text; engine `paste_text_or_html` only imports HTML tables). Formatted text copied from another app (TextEdit/Word, RTF) pastes plain. | add `rtf?` paste param + clipboard RTF read + formatting-preserving paste + tests |

## Tasks

1. explore (done): context menu dispatch, double-click selection, Paste in Place target resolution,
   RTF/clipboard paste paths (`canvas/input.rs:579-589`, `menus/context.rs:161-199`,
   `canvas/tests.rs:3092`, `app/commands.rs:84-90`, `panels/pages.rs:902-924`,
   `app/clipboard.rs:205-224`, `engine/cmd/edit.rs:431-522`, `textimport/src/rtf.rs`).
2. general A (#348): prefer the Pages panel's selected page spread when no explicit `spread` param was
   given for paste commands; add regression tests. Files: `crates/ui-egui/src/app/commands.rs`,
   `crates/ui-egui/src/panels/pages.rs` (helper), `crates/ui-egui/src/panels/pages/tests.rs` (tests).
3. general B (#212): read `text/rtf` from the clipboard for caret pastes, add engine `rtf` parameter to
   `edit.paste`/`edit.pasteInPlace`, import via `designcraft_textimport::import_rtf` and paste with
   formatting; tests in engine + UI; `cargo xtask commands` reference update. Files:
   `crates/textimport/src/lib.rs`, `crates/textimport/src/rtf.rs` (test only),
   `crates/engine/src/cmd/edit.rs` (+ its test module), `crates/ui-egui/src/app/clipboard.rs`,
   `docs/user/reference/commands.md` (generated).
   Disjoint from task 2's files; tasks run sequentially so test runs are clean.
4. reviewer: adversarial review (no unintended effect on canvas input, context menus, ordinary paste,
   own-copy paste, cells paste, HTML table paste, Windows/Linux shared code untouched).
5. verifier: targeted tests (ui-egui context menu successors + spelling + clicks + pages, engine
   edit/multi_click, tools), clippy/fmt on changed crates, `cargo xtask layers`, and a live macOS probe
   for #187/#189 and #348/#212 where feasible.
6. Close: update `docs/gaps.md` gap 1 (shrink macOS-fixed parts; keep Windows/Linux items), `ROADMAP.md`,
   state.md, budget.json.

## Acceptance

- #348 fixed with regression test; #212 RTF paste formatting implemented with regression tests; #187/#238/#160/#189 documented as not reproducible on Apple Silicon with command/test evidence.
- No Windows- or Linux-only changes.
- Changed crates pass `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, targeted tests, `cargo xtask layers`.
