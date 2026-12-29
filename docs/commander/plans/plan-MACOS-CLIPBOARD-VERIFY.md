# Plan MACOS-CLIPBOARD-VERIFY

- Task: confirm macOS system clipboard fix (#201, PR #349) on main; add regression test for external text paste.
- Environment: macOS 27.3.1, Apple M1 (arm64).
- Budget: WARN from budget agent (estimate $0.10, cap $0.20, monthly remaining $0.85; budget.json spent_usd stale vs stats).

## Intake

- Type: verification + regression test.
- Observable result: an automated test simulates text copied in an external macOS app pasted into a canvas text field through the native macOS Paste path, and internal copy/paste tests still pass.
- Existing on main:
  - PR #349 merge `07ed40069` (commit `f05e8f5d9`) is an ancestor of `main`.
  - `crates/ui-egui/src/menus/invoke.rs:206-243` (`activate_native`) forwards canvas `edit.copy/cut/paste` to egui (`forward_to_text_edit`, `RequestPaste`).
  - `crates/ui-egui/src/canvas/input.rs:643-661` handles `Event::Paste` for canvas text (`app.run("edit.paste", {"text": t})`).
  - `crates/ui-egui/src/app/clipboard.rs:101-272` (`with_system_clipboard`) + `:205-211` reads `services.clipboard_text` when params carry no text (menu / fallback path).
  - Existing test `menus/tests.rs:2546` `native_copy_and_paste_use_the_system_clipboard_for_canvas_text` passes on main, but its fake clipboard is copied from DesignCraft itself and the paste payload "world" is a literal, not external clipboard text.
- Gap hypothesis: no test holds external-app text (`copy_elsewhere`, `own = None`) and drives native macOS Paste (`activate_native` -> RequestPaste -> Event::Paste from the clipboard) into a canvas text field; fallback path (no text param, `clipboard_text` service) also untested for canvas text on native menu.

## Tasks (disjoint)

1. explore (low): confirm code path and list existing tests; provide file:line; flag any missing piece in the fallback path. Output <=10 bullets.
2. general (high): add regression test(s) only in `crates/ui-egui/src/menus/tests.rs`:
   - external app copy via `test_clipboard::copy_elsewhere`; native menu `edit.paste` on active canvas text -> RequestPaste -> `Event::Paste` carrying fake clipboard text -> text inserted at caret, no stale internal object anchored.
   - fallback: native menu `edit.pasteWithoutFormatting` (no text param) reads `clipboard_text` and inserts external text.
   - complete code only if the new test reveals an incomplete fix.
   Acceptance: `cargo test -p designcraft-ui-egui --lib` targeted tests pass; `cargo fmt`/`clippy` clean on touched crate.
3. reviewer (default): adversarial review of test and fallback path diff; PASS/FAIL with file:line.
4. verifier: run targeted clipboard tests, internal copy/paste tests, `cargo xtask layers`; report commands + results.

## Gates

- `cargo test -p designcraft-ui-egui --lib clipboard` (or named tests)
- `cargo clippy -p designcraft-ui-egui --all-targets -- -D warnings`
- `cargo xtask layers`
- Commander final `cargo xtask ci` if budget allows; otherwise report.

## Escalation

- Max 2 review-fix cycles.
- Any change beyond test file (+ minimal fix in clipboard fallback path) requires plan review first.
