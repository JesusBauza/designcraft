# Plan MACOS-BASIC-EDITING-RISKS

Date: 2026-12-28 · Host: macOS 27.3.1 (26C91), Apple M1 (arm64) · Budget: estimate $0.35, cap $0.75
Follow-up to MACOS-BASIC-EDITING: attend the residual review risks.

## Residual risks to attend

1. `paste_text_or_markup` (`crates/engine/src/cmd/edit.rs`) refusal error wording:
   - currently turns fallback warnings into an error that still says "; pasted as text" when nothing pasted;
   - turns HTML non-table warnings (e.g. lost link addresses) into error text for HTML-only/no-text paste;
   - matches the exact message string `"clipboard is empty"` to decide fallback failure.
   Fix: separate format-failure reasons from fallback warnings; on successful plain fallback keep
   `"; pasted as text"` warnings; on refusal (no plain text fallback) return a refusal error such as
   `the clipboard holds no text; the copied formatting could not be read (<reason>)` (and never
   "pasted as text"); plain `clipboard holds no text` when only HTML non-table warnings exist; decide
   fallback availability directly (no exact error-string matching). Tests updated/added.
2. `paste_input` (`crates/ui-egui/src/app/control_clipboard.rs`) `has_markup` checks `rtf` and `html`,
   but `edit.pasteInPlace` documents/forwards only `rtf`. Narrow to `rtf` only.
3. RTF file import still rejects a UTF-8 BOM (`crates/textimport/src/lib.rs` `import`/`import_with` →
   `rtf::import` does not strip it; clipboard `import_rtf` does). Move BOM strip into
   `crates/textimport/src/rtf.rs::import` (or handle before detection if `craft-file-formats`
   needs it) so both clipboard and file import skip a BOM. Test `import("x.rtf", BOM bytes)`.
4. UI test gaps: add UI `app.run` coverage for explicit `edit.paste {text, rtf}` formatting,
   `plainText: true` + `rtf` stays plain, explicit invalid `rtf` param falls back to plain with
   warning, and caret in a table cell does not read `text/rtf` (if practical with existing helpers).
5. Pages-panel paste tests: add a facing-pages Paste in Place test (selected page -> its spread)
   and a multi-page selection test (anchor page chosen; doc comment already corrected).

## Flow

- explore (inline, done): current code inspected; craft-platform RTF/UTF-8 verified; `craft_rtf` BOM
  behaviour checked.
- budget: MACOS-BASIC-EDITING-RISKS estimate $0.35, cap $0.75 (monthly remaining checked).
- general: implement risks 1-5 with focused tests, run changed-crate gates.
- general: done — risks 1-5 fixed with tests; textimport 101+1, engine cmd::edit 90, UI clipboard 44, pages 69, clippy/fmt/layers clean.
- reviewer: done — PASS (info-only residuals: objects-fallback warning wording, empty-snapshot edge, extension-less BOM sniffing in craft-libs, right-page-only facing test).
- verifier: done — textimport 101+1, engine cmd::edit 90, UI clipboard 44, pages 69, clippy all-targets clean, fmt check clean, `cargo xtask layers` OK (21), git status unchanged.
- close: state.md and budget.json updated ($0.12 spent vs $0.35 estimate / $0.75 cap). No command spec change; `docs/user/reference/commands.md` untouched by follow-up.
